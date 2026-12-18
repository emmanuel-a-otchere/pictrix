//! Dialog and modal components styled via design tokens.

use crate::theme::ComponentContext;
use design_tokens::semantic;
use egui::{Align, Color32, Context, Id, Layout, RichText, Ui, Window};

/// A themed dialog window.
///
/// Renders as a modal window with design token styling, title bar,
/// and optional action buttons.
pub struct ThemedDialog<'a> {
    ctx: &'a ComponentContext<'a>,
    id: Id,
    title: String,
    open: &'a mut bool,
    resizable: bool,
    collapsible: bool,
}

impl<'a> ThemedDialog<'a> {
    pub fn new(
        ctx: &'a ComponentContext<'a>,
        _egui_ctx: &Context,
        title: impl Into<String>,
        open: &'a mut bool,
    ) -> Self {
        let title_str = title.into();
        Self {
            ctx,
            id: Id::new(&title_str),
            title: title_str,
            open,
            resizable: false,
            collapsible: false,
        }
    }

    pub fn resizable(mut self, resizable: bool) -> Self {
        self.resizable = resizable;
        self
    }

    pub fn collapsible(mut self, collapsible: bool) -> Self {
        self.collapsible = collapsible;
        self
    }

    /// Render the dialog with the given content closure.
    /// Returns true if the dialog is still open.
    pub fn show<R>(self, egui_ctx: &Context, add_contents: impl FnOnce(&mut Ui) -> R) -> Option<R> {
        if !*self.open {
            return None;
        }

        let fill = self.ctx.color(&semantic::surface::DIALOG);
        let radius = self.ctx.metrics().bottom_sheet_radius;
        let title_color = self.ctx.color(&semantic::text::PRIMARY);

        let mut result = None;
        let window = Window::new(RichText::new(&self.title).color(title_color).strong())
            .id(self.id)
            .open(self.open)
            .resizable(self.resizable)
            .collapsible(self.collapsible)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .frame(
                egui::Frame::new()
                    .fill(fill)
                    .corner_radius(egui::CornerRadius::same(radius as u8))
                    .inner_margin(egui::Margin::same(self.ctx.spacing("5") as i8))
                    .shadow(egui::epaint::Shadow {
                        offset: [0, 8],
                        blur: 16,
                        spread: 0,
                        color: Color32::from_black_alpha(60),
                    }),
            );

        window.show(egui_ctx, |ui| {
            result = Some(add_contents(ui));
        });

        result
    }
}

/// A confirmation dialog with confirm/cancel buttons.
pub struct ConfirmDialog<'a> {
    ctx: &'a ComponentContext<'a>,
    title: String,
    message: String,
    confirm_label: String,
    cancel_label: String,
    open: &'a mut bool,
    on_confirm: Box<dyn FnOnce() + 'a>,
}

impl<'a> ConfirmDialog<'a> {
    pub fn new(
        ctx: &'a ComponentContext<'a>,
        title: impl Into<String>,
        message: impl Into<String>,
        open: &'a mut bool,
        on_confirm: impl FnOnce() + 'a,
    ) -> Self {
        Self {
            ctx,
            title: title.into(),
            message: message.into(),
            confirm_label: "Confirm".to_string(),
            cancel_label: "Cancel".to_string(),
            open,
            on_confirm: Box::new(on_confirm),
        }
    }

    pub fn confirm_label(mut self, label: impl Into<String>) -> Self {
        self.confirm_label = label.into();
        self
    }

    pub fn cancel_label(mut self, label: impl Into<String>) -> Self {
        self.cancel_label = label.into();
        self
    }

    /// Render the confirmation dialog.
    /// Returns true if confirmed, false if cancelled or dismissed.
    pub fn show(self, egui_ctx: &Context) -> bool {
        if !*self.open {
            return false;
        }

        let mut confirmed = false;
        let fill = self.ctx.color(&semantic::surface::DIALOG);
        let radius = self.ctx.metrics().bottom_sheet_radius;

        Window::new(&self.title)
            .open(self.open)
            .anchor(egui::Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .resizable(false)
            .collapsible(false)
            .frame(
                egui::Frame::new()
                    .fill(fill)
                    .corner_radius(egui::CornerRadius::same(radius as u8))
                    .inner_margin(egui::Margin::same(self.ctx.spacing("5") as i8)),
            )
            .show(egui_ctx, |ui| {
                ui.label(self.ctx.body(&self.message));
                ui.add_space(self.ctx.spacing("4"));

                ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
                    if crate::button::primary_button(self.ctx, ui, &self.confirm_label).clicked() {
                        confirmed = true;
                    }
                    if crate::button::secondary_button(self.ctx, ui, &self.cancel_label).clicked()
                    {
                        // Cancel handled via open flag
                    }
                });
            });

        if confirmed {
            *self.open = false;
            (self.on_confirm)();
        }

        confirmed
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use design_tokens::themes;
    use design_tokens::SharedTokenProvider;

    #[test]
    fn test_dialog_builder() {
        let provider = SharedTokenProvider::new(themes::PLAIN_GREY_DARK.clone());
        let ctx = ComponentContext::new(&provider);
        let egui_ctx = Context::default();
        let mut open = true;

        let dialog = ThemedDialog::new(&ctx, &egui_ctx, "Test Dialog", &mut open)
            .resizable(true)
            .collapsible(false);

        assert_eq!(dialog.title, "Test Dialog");
        assert!(dialog.resizable);
        assert!(!dialog.collapsible);
    }

    #[test]
    fn test_confirm_dialog_builder() {
        let provider = SharedTokenProvider::new(themes::PLAIN_GREY_DARK.clone());
        let ctx = ComponentContext::new(&provider);
        let mut open = true;

        let dialog = ConfirmDialog::new(
            &ctx,
            "Delete Photo",
            "Are you sure you want to delete this photo?",
            &mut open,
            || {},
        )
        .confirm_label("Delete")
        .cancel_label("Keep");

        assert_eq!(dialog.confirm_label, "Delete");
        assert_eq!(dialog.cancel_label, "Keep");
    }
}
