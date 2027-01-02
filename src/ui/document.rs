use crate::{
    Welcome,
    history::Message,
    ui::{metrics as st, text::Layout},
};
use gpui::{Context, Div, Window, div, img, prelude::*, px, rgb};
use portalgram::media::document::Document;

impl Welcome {
    pub fn document_message(
        &self,
        message: &Message,
        file: &Document,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let available = (f32::from(window.viewport_size().width)
            - self.content_left()
            - self.picker_reserved()
            - 72.)
            .max(1.);
        let thumb = file.thumbnail;
        let size = if thumb {
            st::FILE_THUMB_SIZE
        } else {
            st::FILE_ICON_SIZE
        };
        let left = if thumb { 6. } else { 12. };
        let top = if thumb { 6. } else { 8. };
        let skip = if thumb {
            st::FILE_THUMB_SKIP
        } else {
            st::FILE_ICON_SKIP
        };
        let name_left = left + size + skip;
        let name = file.name.replace(['\n', '\r'], " ");
        let measured = Layout::new(&name, st::MEDIA_MAX_SIZE, 13., 0xffffff, 18., window).width;
        let width = (measured + name_left + 10.)
            .max(st::FILE_MIN_WIDTH)
            .min(st::MEDIA_MAX_SIZE)
            .min(available);
        let height = top * 2. + size;
        let id = message.id;
        let key = (self.login.selected_chat.unwrap_or(0), id);
        let file_preview =
            file.image || file.mime.starts_with("video/") || file.mime == "image/gif";
        let action = if file.loading {
            "cancel"
        } else if file.loaded {
            "open"
        } else {
            "download"
        };
        let mut preview = div()
            .absolute()
            .left(px(left))
            .top(px(top))
            .size(px(size))
            .rounded(px(12.));
        if thumb {
            if let Some(image) = self.media_image(key) {
                preview = preview.child(
                    img(image)
                        .size_full()
                        .object_fit(gpui::ObjectFit::Cover)
                        .rounded(px(12.)),
                );
            }
            preview = preview.child(self.media_observer(key, false));
        }
        if !thumb || !file.loaded || file.loading {
            let icon = if file.loading {
                "file_cancel"
            } else if !file.loaded {
                "file_download"
            } else if file.image {
                "file_image"
            } else {
                "file_document"
            };
            preview = preview.child(
                div()
                    .absolute()
                    .inset_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .child(
                        div()
                            .size(px(st::FILE_ICON_SIZE))
                            .rounded_full()
                            .bg(rgb(self.color(0x5288b8)))
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(self.icons.kit[icon].render()),
                    ),
            );
        }
        let name_top = if thumb {
            st::FILE_THUMB_NAME_TOP
        } else {
            st::FILE_NAME_TOP
        };
        let status_top = if thumb {
            st::FILE_THUMB_STATUS_TOP
        } else {
            st::FILE_STATUS_TOP
        };
        let row = div()
            .id(("document", id as u64))
            .relative()
            .w(px(width))
            .h(px(height))
            .cursor_pointer()
            .child(preview)
            .child(
                div()
                    .absolute()
                    .left(px(name_left))
                    .right(px(10.))
                    .top(px(name_top))
                    .text_size(px(13.))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .line_height(px(18.))
                    .text_color(rgb(self.color(0xffffff)))
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .child(name),
            )
            .child(
                div()
                    .absolute()
                    .left(px(name_left))
                    .right(px(if thumb { 10. } else { 80. }))
                    .top(px(status_top))
                    .text_size(px(13.))
                    .line_height(px(18.))
                    .text_color(rgb(self.color(0x7da8d3)))
                    .whitespace_nowrap()
                    .text_ellipsis()
                    .child(file.status.clone()),
            )
            .on_click(cx.listener(move |view, _, _, cx| {
                if !view.login.selected_messages.is_empty() {
                    view.login.toggle_selection(id);
                } else {
                    if action == "open" && file_preview {
                        view.open_media(key);
                    } else {
                        view.login.command(&format!("document:{id}|{action}"));
                    }
                }
                cx.notify();
            }))
            .on_mouse_down(
                gpui::MouseButton::Right,
                cx.listener(move |view, event: &gpui::MouseDownEvent, _, cx| {
                    view.open_message_context(id, event.position);
                    cx.stop_propagation();
                    cx.notify();
                }),
            );
        let mut body = div()
            .relative()
            .flex_shrink_0()
            .w(px(width))
            .rounded(px(st::BUBBLE_RADIUS))
            .bg(rgb(self.color(if message.out {
                0x2b5278
            } else {
                0x182533
            })))
            .child(self.ripple_row(format!("document-{id}"), row, cx));
        if file.caption.is_empty() {
            body = body.child(
                div()
                    .absolute()
                    .right(px(8.))
                    .bottom(px(5.))
                    .child(self.message_info(message, false, window)),
            );
        } else {
            body = body.child(self.media_caption(
                message,
                &file.caption,
                width,
                &message.custom_emoji,
                window,
                cx,
            ));
        }
        body
    }
}
