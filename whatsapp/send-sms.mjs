#!/usr/bin/env node
// SMS via aspsms.com (JSON API) — third channel after WhatsApp and Signal.
// Credentials live OUTSIDE the repo in ~/.config/pegelstand/aspsms.txt
// (chmod 600), lines `userkey=…`, `password=…`, optional `originator=…`
// (alphanumeric max 11 chars, or a phone number that was unlocked once via
// `--unlock <nr>` + `--unlock-code <nr> <code>`; default "PumpTsuri") and
// optional `signature=…` (appended as last line, e.g. the sender's name —
// an SMS shows either a name or a number as sender, never both).
//
// CLI:    node send-sms.mjs <number> <text…>
//         node send-sms.mjs --credits
//         node send-sms.mjs --unlock <nr> | --unlock-code <nr> <code>
// Module: import { smsConfigured, sendSms, checkCredits } from "./send-sms.mjs"

import { readFileSync, existsSync } from "fs";
import { resolve } from "path";
import { homedir } from "os";
import { fileURLToPath } from "url";

const CRED_FILE = resolve(homedir(), ".config/pegelstand/aspsms.txt");
const API = "https://json.aspsms.com";

function creds() {
  if (!existsSync(CRED_FILE)) return null;
  const c = {};
  for (const line of readFileSync(CRED_FILE, "utf8").split("\n")) {
    const i = line.indexOf("=");
    if (i > 0) c[line.slice(0, i).trim()] = line.slice(i + 1).trim();
  }
  return c.userkey && c.password ? c : null;
}

export function smsConfigured() {
  return process.env.WA_NO_SMS !== "1" && creds() !== null;
}

// Characters outside the GSM-7 alphabet force UCS-2 (70 instead of 160 chars
// per SMS part) — replace the few the welcome texts use.
function gsmFriendly(text) {
  return text.replace(/[—–]/g, "-").replace(/°\s?C/g, " Grad").replace(/[„“”]/g, '"').replace(/[‘’]/g, "'");
}

async function call(endpoint, body) {
  const c = creds();
  if (!c) throw new Error(`no credentials in ${CRED_FILE}`);
  const res = await fetch(`${API}/${endpoint}`, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify({ UserName: c.userkey, Password: c.password, ...body(c) }),
  });
  const j = await res.json();
  if (j.StatusCode !== "1") throw new Error(`aspsms ${j.StatusCode}: ${j.StatusInfo}`);
  return j;
}

export async function checkCredits() {
  return (await call("CheckCredits", () => ({}))).Credits;
}

// One-time unlock of a phone number as originator: aspsms sends a code by SMS
// to that number, which is then confirmed with UnlockOriginator (field name
// `UnlockCode` — `OriginatorUnlockCode` is silently rejected with code 30).
export async function sendUnlockCode(nr) {
  return call("SendOriginatorUnlockCode", () => ({ Originator: nr }));
}
export async function unlockOriginator(nr, code) {
  return call("UnlockOriginator", () => ({ Originator: nr, UnlockCode: code }));
}

export async function sendSms(number, text) {
  const nr = number.startsWith("+") ? number : `+${number.replace(/\D/g, "")}`;
  return call("SendSimpleTextSMS", (c) => ({
    Originator: c.originator || "PumpTsuri",
    Recipients: [nr],
    MessageText: gsmFriendly(c.signature ? `${text}\n${c.signature}` : text),
  }));
}

if (process.argv[1] === fileURLToPath(import.meta.url)) {
  const [, , first, ...rest] = process.argv;
  try {
    if (first === "--unlock") {
      await sendUnlockCode(rest[0]);
      console.log(`Unlock-Code an ${rest[0]} gesendet`);
    } else if (first === "--unlock-code") {
      await unlockOriginator(rest[0], rest[1]);
      console.log(`✓ ${rest[0]} als Absender freigeschaltet`);
    } else if (first === "--credits") {
      console.log(`Credits: ${await checkCredits()}`);
    } else if (first && rest.length) {
      await sendSms(first, rest.join(" "));
      console.log(`✓ SMS an ${first} übergeben`);
    } else {
      console.error("Usage: node send-sms.mjs <number> <text…> | --credits | --unlock <nr> | --unlock-code <nr> <code>");
      process.exit(2);
    }
  } catch (e) {
    console.error(`✗ ${e.message}`);
    process.exit(1);
  }
}
