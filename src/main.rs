mod catalog;

slint::include_modules!();

fn apply_page(ui: &AppWindow, id: &str) {
    let page = catalog::page_for(id);
    ui.set_selected_id(id.into());
    ui.set_page_title(page.title);
    ui.set_page_icon_kind(page.icon_kind);
    ui.set_page_icon_bg(page.icon_bg);
    ui.set_page_kind(page.kind);
    ui.set_groups(page.groups);
}

fn main() -> Result<(), slint::PlatformError> {
    let ui = AppWindow::new()?;
    ui.set_items(catalog::sidebar_items());
    apply_page(&ui, "wifi");

    let ui_handle = ui.as_weak();
    ui.on_select_item(move |id| {
        if let Some(ui) = ui_handle.upgrade() {
            apply_page(&ui, id.as_str());
        }
    });

    ui.run()
}
