<?php
/**
 * Plugin Name:       Pump Tsüri Book
 * Description:       Buchung von Pumpfoil-Lektionen (Indoor im Pool, auf dem See), Workshops und Privatlektionen mit Platzkontingent, Preisoptionen und Swiss-QR-Rechnung (PDF). Kurzcode: [pumptsueri_book]
 * Version:           0.6.2
 * Requires PHP:      7.4
 * Author:            Zeno Davatz
 * License:           GPL-3.0-or-later
 * License URI:       https://www.gnu.org/licenses/gpl-3.0.html
 * Text Domain:       pumptsueri-book
 *
 * Copyright (C) 2026 Zeno Davatz
 *
 * This program is free software: you can redistribute it and/or modify it
 * under the terms of the GNU General Public License as published by the Free
 * Software Foundation, either version 3 of the License, or (at your option)
 * any later version. This program is distributed in the hope that it will be
 * useful, but WITHOUT ANY WARRANTY; without even the implied warranty of
 * MERCHANTABILITY or FITNESS FOR A PARTICULAR PURPOSE. See the GNU General
 * Public License for more details: https://www.gnu.org/licenses/gpl-3.0.html
 */

if ( ! defined( 'ABSPATH' ) ) {
	exit;
}

define( 'PTBOOK_VERSION', '0.6.2' );
define( 'PTBOOK_DB', 5 );
define( 'PTBOOK_DIR', plugin_dir_path( __FILE__ ) );
define( 'PTBOOK_URL', plugin_dir_url( __FILE__ ) );

require_once PTBOOK_DIR . 'includes/qr.php';
require_once PTBOOK_DIR . 'includes/qrrechnung.php';
require_once PTBOOK_DIR . 'includes/daten.php';
require_once PTBOOK_DIR . 'includes/formular.php';
require_once PTBOOK_DIR . 'includes/admin.php';
require_once PTBOOK_DIR . 'includes/api.php';

register_activation_hook( __FILE__, array( 'PTBook_Daten', 'tabellen_anlegen' ) );
add_action( 'plugins_loaded', array( 'PTBook_Daten', 'tabellen_pruefen' ) );

PTBook_Formular::init();
PTBook_Admin::init();
PTBook_API::init();
