use adw::prelude::*;

const VERSION: &str = env!("CARGO_PKG_VERSION");

pub fn show_about(parent: &impl IsA<gtk::Widget>) {
    let dialog = adw::AboutDialog::builder()
        .application_name("XylarBlox")
        .application_icon(crate::APP_ID)
        .developer_name("XylarBlox")
        .version(VERSION)
        .license_type(gtk::License::Gpl30Only)
        .comments("A bootstrapper for the macOS Roblox Player and Studio, running on Linux through Rosemary.")
        .build();
    dialog.present(Some(parent));
}
