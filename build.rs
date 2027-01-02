use image::{Rgba, RgbaImage};
use std::path::PathBuf;

fn main() {
    println!("cargo:rerun-if-changed=assets/icons/iconmain.ico");
    println!("cargo:rerun-if-changed=portalgram.rc");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        embed_resource::compile("portalgram.rc", embed_resource::NONE)
            .manifest_required()
            .expect("Windows application icon");
    }
    println!("cargo:rerun-if-env-changed=TDESKTOP_SOURCE");
    let source = PathBuf::from(std::env::var_os("TDESKTOP_SOURCE").unwrap_or_else(|| "..".into()));
    let output = PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
    for (index, name) in ["iconmain", "1", "2", "3", "4", "5"]
        .into_iter()
        .enumerate()
    {
        let file = format!("assets/icons/{name}.ico");
        println!("cargo:rerun-if-changed={file}");
        let brand = std::fs::read(file).unwrap();
        let count = u16::from_le_bytes(brand[4..6].try_into().unwrap()) as usize;
        let mut entries = Vec::new();
        for entry in (0..count).map(|i| 6 + i * 16) {
            let start =
                u32::from_le_bytes(brand[entry + 12..entry + 16].try_into().unwrap()) as usize;
            let length =
                u32::from_le_bytes(brand[entry + 8..entry + 12].try_into().unwrap()) as usize;
            let mut round = image::load_from_memory(&brand[start..start + length])
                .unwrap()
                .into_rgba8();
            let radius = round.width() as f32 / 2.;
            for (x, y, pixel) in round.enumerate_pixels_mut() {
                let coverage = (radius + 0.5
                    - (x as f32 + 0.5 - radius).hypot(y as f32 + 0.5 - radius))
                .clamp(0., 1.);
                pixel[3] = (f32::from(pixel[3]) * coverage).round() as u8;
            }
            let edge = round.width();
            let mut png = std::io::Cursor::new(Vec::new());
            round.write_to(&mut png, image::ImageFormat::Png).unwrap();
            if edge == 256 {
                std::fs::write(
                    output.join(format!("artwork_{index}_round.png")),
                    png.get_ref(),
                )
                .unwrap();
            }
            entries.push((edge, png.into_inner()));
        }
        let mut ico = vec![0, 0, 1, 0, entries.len() as u8, 0];
        let mut offset = 6 + entries.len() as u32 * 16;
        for (edge, png) in &entries {
            ico.extend([*edge as u8, *edge as u8, 0, 0, 1, 0, 32, 0]);
            ico.extend((png.len() as u32).to_le_bytes());
            ico.extend(offset.to_le_bytes());
            offset += png.len() as u32;
        }
        for (_, png) in entries {
            ico.extend(png);
        }
        std::fs::write(output.join(format!("artwork_{index}_round.ico")), ico).unwrap();
    }
    for name in [
        "OpenSans-Regular.ttf",
        "OpenSans-SemiBold.ttf",
        "OpenSans-Italic.ttf",
        "OpenSans-SemiBoldItalic.ttf",
    ] {
        let font = source.join("Telegram/lib_ui/fonts").join(name);
        println!("cargo:rerun-if-changed={}", font.display());
        std::fs::copy(font, output.join(name)).expect("Telegram Desktop font");
    }
    for path in [
        "Telegram/lib_ui/ui/basic.style",
        "Telegram/SourceFiles/ui/chat/chat.style",
        "Telegram/SourceFiles/overview/overview.style",
        "Telegram/SourceFiles/chat_helpers/chat_helpers.style",
        "Telegram/SourceFiles/settings/settings.style",
        "Telegram/lib_ui/ui/widgets/widgets.style",
        "Telegram/lib_ui/ui/layers/layers.style",
        "Telegram/SourceFiles/info/info.style",
        "Telegram/SourceFiles/info/profile/info_profile_top_bar.style",
        "Telegram/SourceFiles/ui/effects/credits.style",
    ] {
        println!("cargo:rerun-if-changed={}", source.join(path).display());
    }
    let basic = std::fs::read_to_string(source.join("Telegram/lib_ui/ui/basic.style")).unwrap();
    let chat =
        std::fs::read_to_string(source.join("Telegram/SourceFiles/ui/chat/chat.style")).unwrap();
    let controls = std::fs::read_to_string(
        source.join("Telegram/SourceFiles/chat_helpers/chat_helpers.style"),
    )
    .unwrap();
    let atom = |text: &str, key: &str| {
        text.lines()
            .find_map(|line| {
                line.strip_prefix(&format!("{key}:"))
                    .map(|v| v.split(';').next().unwrap().trim().to_owned())
            })
            .unwrap()
    };
    let number = |text: String| text.trim_end_matches("px").parse::<f32>().unwrap();
    let settings =
        std::fs::read_to_string(source.join("Telegram/SourceFiles/settings/settings.style"))
            .unwrap();
    let widgets =
        std::fs::read_to_string(source.join("Telegram/lib_ui/ui/widgets/widgets.style")).unwrap();
    let layers =
        std::fs::read_to_string(source.join("Telegram/lib_ui/ui/layers/layers.style")).unwrap();
    let profile = std::fs::read_to_string(
        source.join("Telegram/SourceFiles/info/profile/info_profile_top_bar.style"),
    )
    .unwrap();
    let info =
        std::fs::read_to_string(source.join("Telegram/SourceFiles/info/info.style")).unwrap();
    let credits =
        std::fs::read_to_string(source.join("Telegram/SourceFiles/ui/effects/credits.style"))
            .unwrap();
    let profile_padding = atom(&info, "infoProfileTopBarActionButtonsPadding")
        .trim_start_matches("margins(")
        .trim_end_matches(')')
        .split(',')
        .map(|value| number(value.trim().to_owned()))
        .collect::<Vec<_>>();
    let music_padding = atom(&profile, "infoProfileBalancePillPadding")
        .trim_start_matches("margins(")
        .trim_end_matches(')')
        .split(',')
        .map(|value| number(value.trim().to_owned()))
        .collect::<Vec<_>>();
    let block = |text: &str, name: &str| {
        text.split_once(&format!("{name}:"))
            .unwrap()
            .1
            .split_once('{')
            .unwrap()
            .1
            .split('}')
            .next()
            .unwrap()
            .lines()
            .map(str::trim)
            .collect::<Vec<_>>()
            .join("\n")
    };
    let setting_button = block(&settings, "settingsButton");
    let setting_split = block(&settings, "settingsNotificationType");
    let setting_plain = block(&settings, "settingsButtonNoIcon");
    let default_button = block(&widgets, "defaultSettingsButton");
    let profile_button = block(&info, "infoProfileButton");
    let profile_button_padding = atom(&profile_button, "padding")
        .trim_start_matches("margins(")
        .trim_end_matches(')')
        .split(',')
        .map(|value| number(value.trim().to_owned()))
        .collect::<Vec<_>>();
    let main_button = block(&info, "infoMainButton");
    let main_text = number(
        atom(&main_button, "padding")
            .trim_start_matches("margins(")
            .split(',')
            .next()
            .unwrap()
            .trim()
            .to_owned(),
    );
    let overview =
        std::fs::read_to_string(source.join("Telegram/SourceFiles/overview/overview.style"))
            .unwrap();
    let song_style = block(&overview, "overviewFileLayout");
    let song_padding = atom(&song_style, "songPadding")
        .trim_start_matches("margins(")
        .trim_end_matches(')')
        .split(',')
        .map(|value| number(value.trim().to_owned()))
        .collect::<Vec<_>>();
    let song_thumb = number(atom(&song_style, "songThumbSize"));
    let radio = block(&widgets, "defaultRadio");
    let box_button = block(&layers, "defaultBoxButton");
    let box_check = block(&layers, "defaultBoxCheckbox");
    let box_padding = atom(&layers, "boxPadding")
        .trim_start_matches("margins(")
        .trim_end_matches(')')
        .split(',')
        .map(|value| number(value.trim().to_owned()))
        .collect::<Vec<_>>();
    let box_title = atom(&layers, "boxTitlePosition")
        .trim_start_matches("point(")
        .trim_end_matches(')')
        .split(',')
        .map(|value| number(value.trim().to_owned()))
        .collect::<Vec<_>>();
    let box_label = atom(&box_check, "textPosition")
        .trim_start_matches("point(")
        .trim_end_matches(')')
        .split(',')
        .map(|value| number(value.trim().to_owned()))
        .collect::<Vec<_>>();
    let margins = |text: &str| {
        atom(text, "padding")
            .trim_start_matches("margins(")
            .trim_end_matches(')')
            .split(',')
            .map(|value| number(value.trim().to_owned()))
            .collect::<Vec<_>>()
    };
    let button_padding = margins(&setting_button);
    let split_padding = margins(&setting_split);
    let pair = atom(&controls, "historySendSize");
    let dimensions = pair
        .trim_start_matches("size(")
        .trim_end_matches(')')
        .split(',')
        .map(|v| number(v.trim().to_owned()))
        .collect::<Vec<_>>();
    let window_style =
        std::fs::read_to_string(source.join("Telegram/SourceFiles/window/window.style")).unwrap();
    let media_style_path = source.join("Telegram/SourceFiles/media/view/media_view.style");
    println!("cargo:rerun-if-changed={}", media_style_path.display());
    let media_style = std::fs::read_to_string(media_style_path).unwrap();
    let media_pair = |key| {
        atom(&media_style, key)
            .trim_start_matches("size(")
            .trim_end_matches(')')
            .split(',')
            .map(|value| number(value.trim().to_owned()))
            .collect::<Vec<_>>()
    };
    let file_layout = |name: &str| {
        chat.split_once(&format!("{name}: HistoryFileLayout {{"))
            .unwrap()
            .1
            .split('}')
            .next()
            .unwrap()
            .lines()
            .map(str::trim)
            .collect::<Vec<_>>()
            .join("\n")
    };
    let plain_file = file_layout("msgFileLayout");
    let thumb_file = file_layout("msgFileThumbLayout");
    println!(
        "cargo:rerun-if-changed={}",
        source
            .join("Telegram/SourceFiles/window/window.style")
            .display()
    );
    println!(
        "cargo:rerun-if-changed={}",
        source
            .join("Telegram/SourceFiles/chat_helpers/chat_helpers.style")
            .display()
    );
    let selector_source = std::fs::read_to_string(
        source.join("Telegram/SourceFiles/chat_helpers/chat_helpers.style"),
    )
    .unwrap();
    let selector_style = block(&selector_source, "defaultEmojiPan");
    let dino = "assets/tdesktop/icons/app/settings/dino.svg";
    println!("cargo:rerun-if-changed={dino}");
    let tree = resvg::usvg::Tree::from_data(
        &std::fs::read(dino).unwrap(),
        &resvg::usvg::Options::default(),
    )
    .unwrap();
    let mut pixels = resvg::tiny_skia::Pixmap::new(108, 108).unwrap();
    resvg::render(
        &tree,
        resvg::tiny_skia::Transform::from_scale(
            108. / tree.size().width(),
            108. / tree.size().height(),
        ),
        &mut pixels.as_mut(),
    );
    std::fs::write(output.join("notify_dino.png"), pixels.encode_png().unwrap()).unwrap();
    let check_path = source.join("Telegram/SourceFiles/boxes/background_preview_box.style");
    println!("cargo:rerun-if-changed={}", check_path.display());
    let check_source = std::fs::read_to_string(check_path).unwrap();
    let check = block(&check_source, "backgroundCheck");
    let diameter = number(atom(&check, "diameter"));
    let shift = number(atom(&check, "shift"));
    let thickness = number(atom(&check, "thickness"));
    let small = number(atom(&check, "small"));
    let large = number(atom(&check, "large"));
    let stroke = number(atom(&check, "stroke"));
    let tip = atom(&check, "tip");
    let tip = tip.trim_start_matches("point(").trim_end_matches(')');
    let tip = tip
        .split(',')
        .map(|s| number(s.trim().to_owned()))
        .collect::<Vec<_>>();
    let frames = 14u32;
    let edge = (diameter * 3.) as u32;
    let mut atlas = RgbaImage::new(edge * frames, edge);
    for index in 0..frames {
        let progress = index as f32 / (frames - 1) as f32;
        let center = diameter / 2.;
        let svg = if progress <= 0.5 {
            let t = progress * 2.;
            let outer = center - t * shift;
            let inner = (center - thickness) * (1. - t);
            format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" width="{diameter}" height="{diameter}"><defs><mask id="m"><rect width="100%" height="100%" fill="white"/><circle cx="{center}" cy="{center}" r="{inner}" fill="black"/></mask></defs><circle cx="{center}" cy="{center}" r="{outer}" fill="white" mask="url(#m)"/></svg>"#
            )
        } else {
            let t = (progress - 0.5) * 2.;
            let outer = center - (1. - t) * shift;
            let (x, y) = (tip[0], tip[1]);
            let (left_x, left_y) = (x - small * t, y - small * t);
            let (right_x, right_y) = (x + large * t, y - large * t);
            format!(
                r#"<svg xmlns="http://www.w3.org/2000/svg" width="{diameter}" height="{diameter}"><defs><mask id="m"><rect width="100%" height="100%" fill="white"/><path d="M {left_x} {left_y} L {x} {y} L {right_x} {right_y}" fill="none" stroke="black" stroke-width="{stroke}" stroke-linecap="round" stroke-linejoin="round"/></mask></defs><circle cx="{center}" cy="{center}" r="{outer}" fill="white" mask="url(#m)"/></svg>"#
            )
        };
        let tree =
            resvg::usvg::Tree::from_data(svg.as_bytes(), &resvg::usvg::Options::default()).unwrap();
        let mut pixels = resvg::tiny_skia::Pixmap::new(edge, edge).unwrap();
        resvg::render(
            &tree,
            resvg::tiny_skia::Transform::from_scale(3., 3.),
            &mut pixels.as_mut(),
        );
        let image = image::load_from_memory(&pixels.encode_png().unwrap())
            .unwrap()
            .into_rgba8();
        image::imageops::replace(&mut atlas, &image, (index * edge) as i64, 0);
    }
    atlas.save(output.join("notify_service_check.png")).unwrap();
    let notify_path =
        source.join("Telegram/SourceFiles/settings/sections/settings_notifications.style");
    println!("cargo:rerun-if-changed={}", notify_path.display());
    let notify = std::fs::read_to_string(notify_path).unwrap();
    let size = |name: &str| {
        atom(&notify, name)
            .trim_start_matches("size(")
            .trim_end_matches(')')
            .split(',')
            .map(|s| number(s.trim().to_owned()))
            .collect::<Vec<_>>()
    };
    let screen_size = size("notificationsBoxScreenSize");
    let sample_size = size("notificationSampleSize");
    let values = [
        (
            "NOTIFY_MUTE_HEIGHT",
            number(atom(&controls, "historyMessagesTTLPickerHeight")),
        ),
        (
            "NOTIFY_MUTE_ITEM",
            number(atom(&controls, "historyMessagesTTLPickerItemHeight")),
        ),
        ("NOTIFY_SCREEN_WIDTH", screen_size[0]),
        ("NOTIFY_SCREEN_HEIGHT", screen_size[1]),
        (
            "NOTIFY_SCREEN_TOP",
            number(atom(&notify, "notificationsBoxScreenTop")),
        ),
        ("NOTIFY_SAMPLE_WIDTH", sample_size[0]),
        ("NOTIFY_SAMPLE_HEIGHT", sample_size[1]),
        (
            "NOTIFY_SAMPLE_SKIP",
            number(atom(&notify, "notificationsSampleSkip")),
        ),
        (
            "NOTIFY_SAMPLE_TOP",
            number(atom(&notify, "notificationsSampleTopSkip")),
        ),
        (
            "NOTIFY_SAMPLE_BOTTOM",
            number(atom(&notify, "notificationsSampleBottomSkip")),
        ),
        (
            "NOTIFY_SAMPLE_GAP",
            number(atom(&notify, "notificationsSampleMargin")),
        ),
        ("NOTIFY_CHECK_DIAMETER", diameter),
        (
            "NOTIFY_ACCOUNT_HEIGHT",
            number(atom(
                &block(&settings, "settingsNotificationType"),
                "height",
            )),
        ),
        ("PACK_WIDTH", number(atom(&layers, "boxWideWidth"))),
        ("PACK_CELL", 64.),
        ("PACK_TITLE", number(atom(&layers, "boxTitleHeight"))),
        ("PACK_FOOTER", 66.),
        (
            "PACK_MAX_HEIGHT",
            number(atom(&selector_source, "stickersMaxHeight")),
        ),
        (
            "STICKER_MAX",
            (number(atom(&chat, "maxStickerSize")) * 0.85).round(),
        ),
        (
            "COMPOSER_EMOJI_LINE",
            number(atom(&selector_source, "historyEmojiCircleLine")),
        ),
        (
            "SELECTOR_STICKER_MIN",
            number(atom(&selector_source, "stickerPanWidthMin")),
        ),
        (
            "SELECTOR_STICKER_PADDING",
            number(atom(&selector_source, "stickerPanPadding")),
        ),
        (
            "SELECTOR_GIF_LEFT",
            number(atom(&selector_source, "inlineResultsLeft")),
        ),
        (
            "SELECTOR_GIF_SKIP",
            number(atom(&selector_source, "inlineResultsSkip")),
        ),
        (
            "SELECTOR_GIF_HEIGHT",
            number(atom(&selector_source, "inlineMediaHeight")),
        ),
        (
            "SELECTOR_GIF_MIN",
            number(atom(&selector_source, "inlineResultsMinWidth")),
        ),
        (
            "SELECTOR_TABS",
            number(atom(&block(&widgets, "defaultTabsSlider"), "height")),
        ),
        (
            "SELECTOR_WIDTH",
            number(atom(&selector_source, "emojiPanWidth")),
        ),
        (
            "SELECTOR_MIN_HEIGHT",
            number(atom(&selector_source, "emojiPanMinHeight")),
        ),
        (
            "SELECTOR_MAX_HEIGHT",
            number(atom(&selector_source, "emojiPanMaxHeight")),
        ),
        (
            "SELECTOR_CELL",
            number(atom(&selector_style, "desiredSize")),
        ),
        (
            "SELECTOR_ROW_SUB",
            number(atom(&selector_style, "verticalSizeSub")),
        ),
        ("SELECTOR_HEADER", number(atom(&selector_style, "header"))),
        ("SELECTOR_FOOTER", number(atom(&selector_style, "footer"))),
        (
            "SELECTOR_EMOJI",
            number(atom(&basic, "emojiSize")) * 4. / 3.,
        ),
        (
            "FILTERS_WIDTH",
            number(atom(&window_style, "windowFiltersWidth")),
        ),
        ("FONT_SIZE", number(atom(&basic, "fsize"))),
        (
            "REPLY_HEADER_HEIGHT",
            number(atom(&controls, "historyReplyHeight")),
        ),
        (
            "REPLY_HEADER_SKIP",
            number(atom(&controls, "historyReplySkip")),
        ),
        ("REPLY_TOP", number(atom(&chat, "historyReplyTop"))),
        ("REPLY_BOTTOM", number(atom(&chat, "historyReplyBottom"))),
        ("BUTTON_WIDTH", dimensions[0]),
        ("BUTTON_HEIGHT", dimensions[1]),
        ("SEND_RIGHT", number(atom(&controls, "historySendRight"))),
        (
            "SEND_PADDING",
            number(atom(&controls, "historySendPadding")),
        ),
        (
            "FIELD_HEIGHT",
            dimensions[1] - 2. * number(atom(&controls, "historySendPadding")),
        ),
        (
            "FIELD_MAX_HEIGHT",
            number(atom(&controls, "historyComposeFieldMaxHeight")),
        ),
        ("DATE_SPACE", number(atom(&chat, "msgDateSpace"))),
        (
            "DATE_DELTA_X",
            number(
                atom(&chat, "msgDateDelta")
                    .trim_start_matches("point(")
                    .split(',')
                    .next()
                    .unwrap()
                    .trim()
                    .to_owned(),
            ),
        ),
        (
            "SEND_STATE_SPACE",
            number(atom(&chat, "historySendStateSpace")),
        ),
        (
            "HISTORY_BOTTOM",
            number(atom(&chat, "historyPaddingBottom")),
        ),
        ("WAVE_BAR", number(atom(&chat, "msgWaveformBar"))),
        ("WAVE_SKIP", number(atom(&chat, "msgWaveformSkip"))),
        ("WAVE_MIN", number(atom(&chat, "msgWaveformMin"))),
        ("WAVE_MAX", number(atom(&chat, "msgWaveformMax"))),
        ("BUBBLE_RADIUS", number(atom(&chat, "bubbleRadiusLarge"))),
        ("MESSAGE_MAX_WIDTH", number(atom(&chat, "msgMaxWidth"))),
        ("MEDIA_MAX_SIZE", number(atom(&chat, "maxMediaSize"))),
        (
            "SEARCH_ROW_HEIGHT",
            number(atom(
                &std::fs::read_to_string(source.join("Telegram/SourceFiles/dialogs/dialogs.style"))
                    .unwrap(),
                "dialogsRowHeight",
            )),
        ),
        (
            "SEARCH_SECTION_HEIGHT",
            number(atom(
                &std::fs::read_to_string(source.join("Telegram/SourceFiles/dialogs/dialogs.style"))
                    .unwrap(),
                "searchedBarHeight",
            )),
        ),
        ("PROFILE_WIDTH", number(atom(&info, "infoDesiredWidth"))),
        (
            "PROFILE_LAYER_TOP_MIN",
            number(atom(&info, "infoLayerTopMinimal")),
        ),
        (
            "PROFILE_LAYER_TOP_MAX",
            number(atom(&info, "infoLayerTopMaximal")),
        ),
        (
            "PROFILE_LAYER_MARGIN",
            number(atom(&info, "infoMinimalLayerMargin")),
        ),
        (
            "PROFILE_ACTION_RIPPLE_ALPHA",
            number(atom(&info, "infoProfileTopBarBackdropRippleOpacity")),
        ),
        ("PROFILE_ROW_TEXT", profile_button_padding[0]),
        (
            "PROFILE_ROW_ICON",
            number(atom(&profile_button, "iconLeft")),
        ),
        ("PROFILE_MAIN_TEXT", main_text),
        (
            "PROFILE_ROW_HEIGHT",
            profile_button_padding[1]
                + number(atom(&default_button, "height"))
                + profile_button_padding[3],
        ),
        (
            "PLAYLIST_ROW_HEIGHT",
            song_padding[1] + song_thumb + song_padding[3],
        ),
        ("PLAYLIST_THUMB", song_thumb),
        ("PLAYLIST_ICON_LEFT", song_padding[0]),
        ("PLAYLIST_ICON_TOP", song_padding[1]),
        (
            "PLAYLIST_TEXT_LEFT",
            song_padding[0] + song_thumb + song_padding[2],
        ),
        ("PLAYLIST_TEXT_RIGHT", song_padding[0]),
        (
            "PLAYLIST_NAME_TOP",
            number(atom(&song_style, "songNameTop")),
        ),
        (
            "PLAYLIST_STATUS_TOP",
            number(atom(&song_style, "songStatusTop")),
        ),
        (
            "PLAYLIST_HEADER",
            number(atom(&info, "infoLayerTopBarHeight")),
        ),
        (
            "PLAYLIST_CORNER",
            number(atom(&block(&widgets, "defaultPeerListCheck"), "size")),
        ),
        (
            "PLAYLIST_CORNER_SKIP",
            number(atom(&overview, "overviewCheckSkip")),
        ),
        (
            "PLAYLIST_COVER_RADIUS",
            number(atom(&basic, "roundRadiusSmall")),
        ),
        (
            "PROFILE_COVER_HEIGHT",
            number(
                atom(&info, "infoProfileTopBarHeightMax")
                    .split('+')
                    .next()
                    .unwrap()
                    .trim()
                    .to_owned(),
            ) + number(atom(&info, "infoLayerTopBarHeight")),
        ),
        (
            "PROFILE_ACTION_ICON_TOP",
            number(atom(&info, "infoProfileTopBarActionButtonIconTop")),
        ),
        (
            "PROFILE_ACTION_TEXT_TOP",
            number(atom(&info, "infoProfileTopBarActionButtonIconSize"))
                + number(atom(&info, "infoProfileTopBarActionButtonIconTop"))
                + 1.,
        ),
        (
            "PROFILE_ACTION_TEXT_PADDING",
            number(atom(&info, "infoProfileTopBarActionButtonTextPadding")),
        ),
        ("PROFILE_ACTION_SIDE", profile_padding[0]),
        ("PROFILE_ACTION_BOTTOM", profile_padding[3]),
        (
            "PROFILE_MUSIC_HEIGHT",
            number(atom(&profile, "infoProfileBalancePillHeight")),
        ),
        (
            "PROFILE_MUSIC_SKIP",
            number(atom(&profile, "infoProfileTopBarPillsSkip")),
        ),
        (
            "PROFILE_MUSIC_FONT",
            number(
                atom(&profile, "infoProfileBalancePillLabelFont")
                    .trim_start_matches("font(")
                    .trim_end_matches(')')
                    .to_owned(),
            ),
        ),
        ("PROFILE_MUSIC_LEFT", music_padding[0]),
        ("PROFILE_MUSIC_RIGHT", music_padding[2]),
        (
            "PROFILE_MUSIC_ARROW_SKIP",
            number(atom(&profile, "infoProfileBalancePillArrowSkip")),
        ),
        (
            "PROFILE_MUSIC_FADE",
            number(atom(&profile, "infoProfileBalancePillHeight")),
        ),
        ("RATING_BOX_WIDTH", number(atom(&layers, "boxWideWidth"))),
        (
            "PROFILE_BACKGROUND_SHIFT",
            number(atom(&profile, "infoProfileTopBarPhotoBgShift")),
        ),
        (
            "GIFT_TILE_ART_SIZE",
            number(
                atom(&credits, "giftBoxStickerSize")
                    .trim_start_matches("size(")
                    .split(',')
                    .next()
                    .unwrap()
                    .trim()
                    .to_owned(),
            ),
        ),
        (
            "GIFT_DETAIL_ART_SIZE",
            number(atom(&credits, "creditsHistoryEntryStarGiftSize")),
        ),
        (
            "PROFILE_PHOTO_TOP",
            number(atom(&profile, "infoProfileTopBarPhotoTop")),
        ),
        (
            "PROFILE_PHOTO_SIZE",
            number(atom(&profile, "infoProfileTopBarPhotoSize")),
        ),
        (
            "PROFILE_TITLE_TOP",
            number(atom(&profile, "infoProfileTopBarTitleTop")),
        ),
        (
            "PROFILE_STATUS_TOP",
            number(atom(&profile, "infoProfileTopBarStatusTop")),
        ),
        (
            "PROFILE_ACTION_HEIGHT",
            number(atom(&info, "infoProfileTopBarActionButtonSize")),
        ),
        (
            "PROFILE_ACTION_GAP",
            number(atom(&profile, "infoProfileTopBarActionButtonsSpace")),
        ),
        ("MEDIA_MIN_SIZE", number(atom(&chat, "minPhotoSize"))),
        ("MEDIA_GROUP_SKIP", number(atom(&chat, "historyGroupSkip"))),
        ("FILE_MIN_WIDTH", number(atom(&chat, "msgFileMinWidth"))),
        ("CHOICE_BOX_WIDTH", number(atom(&layers, "boxWidth"))),
        ("CHOICE_BOX_SIDE", box_padding[0]),
        ("CHOICE_BOX_TOP", box_padding[1]),
        (
            "CHOICE_TITLE_HEIGHT",
            number(atom(&layers, "boxTitleHeight")),
        ),
        ("CHOICE_TITLE_TOP", box_title[1]),
        (
            "CHOICE_TITLE_FONT",
            number(
                atom(&layers, "boxTitleFont")
                    .trim_start_matches("font(")
                    .split_whitespace()
                    .next()
                    .unwrap()
                    .to_owned(),
            ),
        ),
        ("CHOICE_LABEL_SKIP", box_label[0]),
        ("CHOICE_BUTTON_HEIGHT", number(atom(&box_button, "height"))),
        (
            "CHOICE_BUTTON_SIDE",
            number(atom(&box_button, "width")).abs() / 2.,
        ),
        ("CHOICE_RADIUS", number(atom(&layers, "boxRadius"))),
        (
            "CHOICE_ROW_SKIP",
            number(atom(&layers, "boxOptionListSkip")),
        ),
        ("RADIO_DIAMETER", number(atom(&radio, "diameter"))),
        ("RADIO_THICKNESS", number(atom(&radio, "thickness"))),
        ("RADIO_OUTER_SKIP", number(atom(&radio, "outerSkip")) / 10.),
        ("RADIO_DOT_SKIP", number(atom(&radio, "skip")) / 10.),
        (
            "RADIO_RIPPLE_PADDING",
            number(atom(&radio, "rippleAreaPadding")),
        ),
        (
            "SETTINGS_ROW_HEIGHT",
            number(atom(&default_button, "height")) + button_padding[1] + button_padding[3],
        ),
        (
            "SETTINGS_SPLIT_HEIGHT",
            number(atom(&setting_split, "height")) + split_padding[1] + split_padding[3],
        ),
        ("SETTINGS_TEXT_LEFT", button_padding[0]),
        ("SETTINGS_TEXT_RIGHT", button_padding[2]),
        (
            "SETTINGS_ICON_LEFT",
            number(atom(&setting_button, "iconLeft")),
        ),
        ("SETTINGS_PLAIN_LEFT", margins(&setting_plain)[0]),
        ("FILE_ICON_SIZE", number(atom(&plain_file, "thumbSize"))),
        ("FILE_THUMB_SIZE", number(atom(&thumb_file, "thumbSize"))),
        ("FILE_ICON_SKIP", number(atom(&plain_file, "thumbSkip"))),
        ("FILE_THUMB_SKIP", number(atom(&thumb_file, "thumbSkip"))),
        ("FILE_NAME_TOP", number(atom(&plain_file, "nameTop"))),
        ("FILE_STATUS_TOP", number(atom(&plain_file, "statusTop"))),
        ("FILE_THUMB_NAME_TOP", number(atom(&thumb_file, "nameTop"))),
        (
            "FILE_THUMB_STATUS_TOP",
            number(atom(&thumb_file, "statusTop")),
        ),
        ("VIEWER_ICON_WIDTH", media_pair("mediaviewIconSize")[0]),
        ("VIEWER_ICON_HEIGHT", media_pair("mediaviewIconSize")[1]),
        (
            "VIEWER_ICON_OVER",
            number(atom(&media_style, "mediaviewIconOver")),
        ),
        (
            "VIEWER_HEADER_TOP",
            number(atom(&media_style, "mediaviewHeaderTop")),
        ),
        (
            "VIEWER_CONTROLLER_HEIGHT",
            media_pair("mediaviewControllerSize")[1],
        ),
        (
            "VIEWER_CONTROL_SIZE",
            number(atom(&media_style, "mediaviewControlSize")),
        ),
        (
            "VIEWER_FADE",
            number(atom(&media_style, "mediaviewFadeDuration")),
        ),
        (
            "VIEWER_TEXT_LEFT",
            number(atom(&media_style, "mediaviewTextLeft")),
        ),
        (
            "VIEWER_TEXT_TOP",
            number(atom(&media_style, "mediaviewTextTop")),
        ),
    ];
    let generated = values
        .iter()
        .map(|(name, value)| format!("pub const {name}:f32={value:?};\n"))
        .collect::<String>();
    std::fs::write(output.join("chat_metrics.rs"), generated).unwrap();
    let widgets_path = source.join("Telegram/lib_ui/ui/widgets/widgets.style");
    println!("cargo:rerun-if-changed={}", widgets_path.display());
    let widgets = std::fs::read_to_string(widgets_path).unwrap();
    let block = |name: &str| {
        widgets
            .split_once(&format!("{name}: "))
            .unwrap()
            .1
            .split_once('{')
            .unwrap()
            .1
            .split('}')
            .next()
            .unwrap()
            .to_owned()
    };
    let property = |block: &str, key: &str| {
        block
            .lines()
            .find_map(|line| {
                line.trim().strip_prefix(&format!("{key}:")).map(|value| {
                    value
                        .trim()
                        .split(';')
                        .next()
                        .unwrap()
                        .trim()
                        .trim_end_matches("px")
                        .parse::<f32>()
                        .unwrap()
                })
            })
            .unwrap()
    };
    let animation = block("defaultPanelAnimation");
    let popup = block("defaultPopupMenu");
    let shadow = block("defaultBoxShadow");
    let values = [
        ("START_WIDTH", property(&animation, "startWidth")),
        ("WIDTH_DURATION", property(&animation, "widthDuration")),
        ("START_HEIGHT", property(&animation, "startHeight")),
        ("HEIGHT_DURATION", property(&animation, "heightDuration")),
        ("ALPHA_DURATION", property(&animation, "opacityDuration")),
        ("FADE_HEIGHT", property(&animation, "fadeHeight")),
        ("SHOW_MS", property(&popup, "showDuration")),
        ("HIDE_MS", property(&popup, "duration")),
        ("RADIUS", property(&popup, "radius")),
        ("SHADOW_BLUR", property(&shadow, "blurRadius")),
        ("SHADOW_ALPHA", property(&shadow, "opacity")),
    ];
    std::fs::write(
        output.join("popup_metrics.rs"),
        values
            .iter()
            .map(|(name, value)| format!("pub const {name}:f32={value:?};\n"))
            .collect::<String>(),
    )
    .unwrap();
    let data = source.join("Telegram/SourceFiles/countries/countries_instance.cpp");
    println!("cargo:rerun-if-changed={}", data.display());
    let contents = std::fs::read_to_string(data).expect("Country catalog");
    let mut rows = String::new();
    for line in contents
        .lines()
        .filter(|l| l.trim().starts_with("{ \"") && l.contains("CallingCodeInfo{"))
    {
        let fields: Vec<_> = line.split('"').collect();
        let prefix = line
            .split_once("CallingCodeInfo{")
            .unwrap()
            .1
            .split('"')
            .nth(1)
            .unwrap();
        rows.push_str(&format!("{}\t{}\t{}\n", fields[1], fields[3], prefix));
    }
    assert!(rows.lines().count() >= 231);
    std::fs::write(output.join("countries.tsv"), rows).unwrap();
    let filter_source = source.join("Telegram/SourceFiles/ui/filter_icons.cpp");
    let filter_styles = source.join("Telegram/SourceFiles/ui/filter_icons.style");
    println!("cargo:rerun-if-changed={}", filter_source.display());
    println!("cargo:rerun-if-changed={}", filter_styles.display());
    let symbols = std::fs::read_to_string(filter_source)
        .unwrap()
        .lines()
        .take_while(|line| line.trim() != "};")
        .filter_map(|line| {
            line.trim()
                .strip_prefix("&st::folders")
                .map(|name| name.trim_end_matches(',').to_owned())
        })
        .filter(|name| {
            !name.ends_with("Active") && !name.starts_with("Tabs") && !name.starts_with("Userpic")
        })
        .collect::<Vec<_>>();
    let styles = std::fs::read_to_string(filter_styles).unwrap();
    let filter_paths = symbols
        .iter()
        .map(|symbol| {
            styles
                .lines()
                .find(|line| line.starts_with(&format!("folders{symbol}:")))
                .unwrap()
                .split('"')
                .nth(1)
                .unwrap()
                .to_owned()
        })
        .collect::<Vec<_>>();
    let filters = (0..symbols.len())
        .flat_map(|i| {
            [
                (format!("filter_{i}"), 0x8393a3ff_u32),
                (format!("filter_active_{i}"), 0x5eb5f7ff_u32),
            ]
        })
        .collect::<Vec<_>>();
    let mut generated = String::from("vec![");
    for i in 0..symbols.len() {
        generated.push_str(&format!(
            "[mask!(\"filter_{i}\"),mask!(\"filter_active_{i}\")],"
        ));
    }
    generated.push(']');
    std::fs::write(output.join("filter_icons.rs"), generated).unwrap();
    let levels = [
        1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 20, 30, 40, 50, 60, 70, 80, 90,
    ];
    let level_masks = levels
        .iter()
        .map(|level| (format!("profile_level{level}"), 0xffffffff_u32))
        .collect::<Vec<_>>();
    let mut generated = String::from("vec![");
    for level in levels {
        generated.push_str(&format!(
            "(\"level{level}\",mask!(\"profile_level{level}\")),"
        ));
    }
    generated.push(']');
    std::fs::write(output.join("level_icons.rs"), generated).unwrap();
    for (name, color) in [
        ("history_file_download", 0xffffffff),
        ("history_file_cancel", 0xffffffff),
        ("history_file_document", 0xffffffff),
        ("history_file_image", 0xffffffff),
        ("viewer_download", 0xffffffff),
        ("viewer_share", 0xffffffff),
        ("viewer_rotate", 0xffffffff),
        ("viewer_next", 0xffffffff),
        ("viewer_previous", 0xffffffff),
        ("viewer_close", 0xffffffff),
        ("viewer_more", 0xffffffff),
        ("viewer_play", 0xffffffff),
        ("viewer_pause", 0xffffffff),
        ("viewer_volume_off", 0xffffffff),
        ("viewer_volume_on", 0xffffffff),
        ("title_button_minimize", 0x576673ff_u32),
        ("title_button_maximize", 0x576673ff),
        ("title_button_restore", 0x576673ff),
        ("title_button_close", 0x576673ff),
        ("bubble_tail_out", 0x2b5278ff),
        ("bubble_tail_in", 0x182533ff),
        ("row_profile", 0x6c7883ff),
        ("kit_profile", 0x6c7883ff),
        ("kit_dock_bounce", 0x6c7883ff),
        ("kit_invite", 0x6c7883ff),
        ("kit_pin", 0x6c7883ff),
        ("kit_calls_receive", 0x6c7883ff),
        ("kit_group_reactions", 0x6c7883ff),
        ("kit_mark_unread", 0x6c7883ff),
        ("kit_create_poll", 0x6c7883ff),
        ("kit_profile_message", 0xffffffff),
        ("kit_profile_mute", 0xffffffff),
        ("kit_profile_unmute", 0xffffffff),
        ("kit_profile_music_arrow", 0xffffffff),
        ("kit_profile_song_play", 0xffffffff),
        ("kit_profile_song_pause", 0xffffffff),
        ("kit_profile_song_download", 0xffffffff),
        ("kit_profile_song_cancel", 0xffffffff),
        ("kit_profile_song_corner_download", 0xffffffff),
        ("kit_profile_song_corner_cancel", 0xffffffff),
        ("kit_profile_set_photo", 0xffffffff),
        ("kit_profile_add_story", 0xffffffff),
        ("kit_profile_edit_info", 0xffffffff),
        ("kit_profile_call", 0xffffffff),
        ("kit_profile_more", 0xffffffff),
        ("kit_profile_close", 0xffffffff),
        ("kit_profile_edit", 0x6c7883ff),
        ("kit_profile_delete", 0x6c7883ff),
        ("kit_profile_block", 0xe85a5aff),
        ("kit_profile_gifts", 0x6c7883ff),
        ("kit_profile_posts", 0x6c7883ff),
        ("kit_rating_gifts", 0x6c7883ff),
        ("kit_rating_users", 0x6c7883ff),
        ("kit_rating_refund", 0x6c7883ff),
        ("kit_rating_crown", 0xffffffff),
        ("kit_rating_warning", 0xffffffff),
        ("kit_media_photos", 0x6c7883ff),
        ("kit_media_videos", 0x6c7883ff),
        ("kit_media_files", 0x6c7883ff),
        ("kit_media_music", 0x6c7883ff),
        ("kit_media_voice", 0x6c7883ff),
        ("kit_media_links", 0x6c7883ff),
        ("kit_notify_check", 0xffffffff),
        ("kit_notify_sound", 0x708499ff),
        ("kit_notify_monitor", 0x708499ff),
        ("kit_media_gif", 0x6c7883ff),
        ("kit_gift_star", 0xffb222ff),
        ("kit_history_down", 0x6c7883ff),
        ("kit_dialog_sending_active", 0xffffffff),
        ("kit_dialog_received_active", 0xffffffff),
        ("kit_dialog_sent_active", 0xffffffff),
        ("kit_dialog_sending", 0x6ab3f5ff),
        ("kit_dialog_received", 0x6ab3f4ff),
        ("kit_dialog_sent", 0x6ab3f4ff),
        ("slide_shadow", 0x000000ff),
        ("kit_name_show", 0x6c7883ff),
        ("kit_phone", 0x6c7883ff),
        ("kit_saved_messages", 0x6c7883ff),
        ("kit_news-24x24", 0x6c7883ff),
        ("kit_wallet-24x24", 0x6c7883ff),
        ("kit_info_notifications", 0x6c7883ff),
        ("kit_lock", 0x6c7883ff),
        ("kit_chat_bubble", 0x6c7883ff),
        ("kit_show_in_folder", 0x6c7883ff),
        ("kit_manage", 0x6c7883ff),
        ("kit_unmute", 0x6c7883ff),
        ("kit_power_usage", 0x6c7883ff),
        ("kit_translate", 0x6c7883ff),
        ("kit_show_in_chat", 0x6c7883ff),
        ("kit_premium", 0x6c7883ff),
        ("kit_star", 0x6c7883ff),
        ("kit_gift_premium", 0x6c7883ff),
        ("kit_shop", 0x6c7883ff),
        ("kit_faq", 0x6c7883ff),
        ("kit_emoji_objects", 0x6c7883ff),
        ("kit_picker_stickers", 0x708499ff),
        ("kit_picker_lock", 0x708499ff),
        ("kit_picker_recent", 0x708499ff),
        ("kit_picker_people", 0x708499ff),
        ("kit_picker_nature", 0x708499ff),
        ("kit_picker_food", 0x708499ff),
        ("kit_picker_activity", 0x708499ff),
        ("kit_picker_travel", 0x708499ff),
        ("kit_picker_objects", 0x708499ff),
        ("kit_picker_symbols", 0x708499ff),
        ("kit_picker_settings", 0x708499ff),
        ("kit_picker_search", 0x708499ff),
        ("kit_settings", 0x6c7883ff),
        ("kit_colors", 0x6c7883ff),
        ("kit_channel", 0x6c7883ff),
        ("kit_groups", 0x6c7883ff),
        ("kit_signed", 0x6c7883ff),
        ("kit_night_mode", 0x6c7883ff),
        ("kit_add_account", 0x6c7883ff),
        ("kit_sidebar_menu", 0x8393a3ff),
        ("kit_settings_add", 0xfffff4ff),
        ("kit_submenu_arrow", 0xf5f5f5ff),
        ("kit_reply", 0x6ab3f3ff),
        ("kit_compose_reply", 0x6ab3f3ff),
        ("reply_cancel", 0x6c7883ff),
        ("kit_edit", 0x6c7883ff),
        ("kit_leave", 0xe85a5aff),
        ("kit_info_back", 0x6c7883ff),
        ("kit_info_close", 0x6c7883ff),
        ("kit_top_bar_search", 0x6c7883ff),
        ("kit_title_menu_dots", 0x6c7883ff),
        ("row_groups", 0x6c7883ff),
        ("row_channel", 0x6c7883ff),
        ("row_name_show", 0x6c7883ff),
        ("row_phone", 0x6c7883ff),
        ("row_saved_messages", 0x6c7883ff),
        ("row_settings", 0x6c7883ff),
        ("round_mute", 0xefefefff),
        ("white_sent", 0xffffffff),
        ("white_received", 0xffffffff),
        ("white_sending", 0xffffffff),
        ("voice_to_text", 0x5288b8ff),
        ("history_sent", 0x6ab3f7ff),
        ("receipt_sending", 0x7da8d5ff),
        ("history_received", 0x6ab3f7ff),
        ("history_file_play", 0xffffffff),
        ("history_file_pause", 0xffffffff),
        ("input_attach", 0x6c7883ff),
        ("input_smile_face", 0x6c7883ff),
        ("input_record", 0x6c7883ff),
        ("input_send", 0x6ab3f3ff),
        ("dialogs_menu", 0x72879bff),
        ("box_button_back", 0x72879bff),
        ("intro_country_dropdown", 0x72879bff),
        ("left", 0x3b7cbdff_u32),
        ("right", 0x3b7cbdff),
        ("plane_trace", 0x3870a8ff),
        ("plane_inner", 0xced9e2ff),
        ("plane_outer", 0x97a9b5ff),
        ("plane_top", 0xffffffff),
    ]
    .into_iter()
    .chain(filters.iter().map(|(name, color)| (name.as_str(), *color)))
    .chain(
        level_masks
            .iter()
            .map(|(name, color)| (name.as_str(), *color)),
    ) {
        let path = if let Some(level) = name.strip_prefix("profile_level") {
            source.join(format!(
                "Telegram/Resources/icons/levels/level{level}_inner-26x26.png"
            ))
        } else if let Some(index) = name.strip_prefix("filter_") {
            let index = index
                .strip_prefix("active_")
                .unwrap_or(index)
                .parse::<usize>()
                .unwrap();
            source.join(format!(
                "Telegram/Resources/icons/{}.png",
                filter_paths[index]
            ))
        } else if [
            "viewer_play",
            "viewer_pause",
            "viewer_volume_off",
            "viewer_volume_on",
        ]
        .contains(&name)
        {
            let icon = match name {
                "viewer_play" => "player_play_big",
                "viewer_pause" => "player_pause_big",
                "viewer_volume_off" => "player_volume_off",
                _ => "player_volume_on",
            };
            source.join(format!("Telegram/Resources/icons/player/{icon}.png"))
        } else if name == "viewer_more" {
            source.join("Telegram/lib_ui/icons/title_menu_dots.png")
        } else if let Some(icon) = name.strip_prefix("viewer_") {
            let icon = match icon {
                "share" => "viewer_share",
                "close" => "title_viewer_button_close",
                "previous" => "next",
                other => other,
            };
            source.join(format!("Telegram/Resources/icons/mediaview/{icon}.png"))
        } else if let Some(state) = name.strip_prefix("kit_dialog_") {
            source.join(format!(
                "Telegram/Resources/icons/dialogs/dialogs_{}.png",
                state.trim_end_matches("_active")
            ))
        } else if name == "kit_news-24x24" {
            source.join("Telegram/Resources/icons/menu/news.svg")
        } else if name == "kit_wallet-24x24" {
            source.join("Telegram/Resources/icons/menu/wallet.svg")
        } else if name == "kit_notify_check" {
            source.join("Telegram/lib_ui/icons/default_checkbox_check.png")
        } else if name == "kit_notify_sound" {
            source.join("Telegram/Resources/icons/menu/sound_enable.png")
        } else if name == "kit_notify_monitor" {
            source.join("Telegram/Resources/icons/monitor.png")
        } else if name == "kit_title_menu_dots" {
            source.join("Telegram/lib_ui/icons/title_menu_dots.png")
        } else if matches!(
            name,
            "kit_profile_message" | "kit_profile_mute" | "kit_profile_unmute" | "kit_profile_call"
        ) {
            source.join(format!(
                "Telegram/Resources/icons/profile/{}.svg",
                &name[12..]
            ))
        } else if let Some(icon) = name.strip_prefix("kit_") {
            let icon = match icon {
                "settings_add" => "settings/add",
                "submenu_arrow" => "menu/submenu_arrow",
                "reply" => "menu/reply",
                "compose_reply" => "chat/input_reply_settings",
                "mark_unread" => "menu/unread",
                "profile_more" => "profile/profile_more",
                "profile_close" => "info/info_close",
                "profile_music_arrow" => "dialogs/dialogs_topic_arrow",
                "profile_song_play" => "player/playlist_play",
                "profile_song_pause" => "player/playlist_pause",
                "profile_song_download" => "player/playlist_download",
                "profile_song_cancel" => "player/playlist_cancel",
                "profile_song_corner_download" => "history_audio_download",
                "profile_song_corner_cancel" => "history_audio_cancel",
                "profile_set_photo" => "photo_editor/camera-24x24",
                "profile_add_story" => "profile/add_story-23x23",
                "profile_edit_info" => "profile/edit_info-23x23",
                "profile_edit" => "info/info_edit",
                "profile_delete" => "info/info_delete",
                "profile_block" => "info/info_block",
                "profile_gifts" => "menu/gift_premium",
                "profile_posts" => "info/info_media_stories",
                "rating_gifts" => "menu/rating_gifts-24x24",
                "rating_users" => "menu/users_stars-24x24",
                "rating_refund" => "menu/rating_refund-24x24",
                "rating_crown" => "limits/filled_rating_crown-24x24",
                "rating_warning" => "levels/level_warning-18x18",
                "media_photos" => "info/info_media_photo",
                "media_videos" => "info/info_media_video",
                "media_files" => "info/info_media_file",
                "media_music" => "info/info_media_audio",
                "media_voice" => "info/info_media_voice",
                "media_links" => "info/info_media_link",
                "media_gif" => "info/info_media_gif",
                "gift_star" => "payments/premium_emoji",
                "history_down" => "history_down_arrow",
                "sidebar_menu" => "dialogs/dialogs_menu",
                "emoji_objects" => "emoji/emoji_objects",
                "picker_stickers" => "menu/stickers",
                "picker_lock" => "emoji/premium_lock",
                "picker_recent" => "emoji/emoji_recent",
                "picker_people" => "emoji/emoji_smile",
                "picker_nature" => "emoji/emoji_nature",
                "picker_food" => "emoji/emoji_food",
                "picker_activity" => "emoji/emoji_activities",
                "picker_travel" => "emoji/emoji_travel",
                "picker_objects" => "emoji/emoji_objects",
                "picker_symbols" => "emoji/emoji_love",
                "picker_settings" => "emoji/emoji_settings",
                "picker_search" => "emoji/emoji_search_input",

                "info_back" => "info/info_back",
                "info_close" => "info/info_close",
                "top_bar_search" => "top_bar_search",
                "title_menu_dots" => "title_menu_dots",
                _ => "",
            };
            if icon.is_empty() {
                source.join(format!("Telegram/Resources/icons/menu/{}.png", &name[4..]))
            } else {
                source.join(format!("Telegram/Resources/icons/{icon}.png"))
            }
        } else if name == "slide_shadow" {
            source.join("Telegram/lib_ui/icons/slide_shadow.png")
        } else if name == "reply_cancel" {
            source.join("Telegram/lib_ui/icons/box_button_close.png")
        } else if name.starts_with("title_button_") || name == "box_button_back" {
            source.join(format!("Telegram/lib_ui/icons/{name}.png"))
        } else if name.starts_with("bubble_tail_") {
            source.join("Telegram/Resources/icons/bubble_tail.png")
        } else if name.starts_with("history_file_")
            || name == "history_received"
            || name == "history_sent"
        {
            source.join(format!("Telegram/Resources/icons/{name}.png"))
        } else if let Some(icon) = name.strip_prefix("row_") {
            source.join(format!("Telegram/Resources/icons/menu/{icon}.png"))
        } else if name == "round_mute" {
            source.join("Telegram/Resources/icons/volume_mute.png")
        } else if let Some(state) = name.strip_prefix("white_") {
            if state == "sending" {
                source.join("Telegram/Resources/icons/dialogs/dialogs_sending.png")
            } else {
                source.join(format!("Telegram/Resources/icons/history_{state}.png"))
            }
        } else if name == "voice_to_text" {
            source.join("Telegram/Resources/icons/chat/voice_to_text.png")
        } else if name == "receipt_sending" {
            source.join("Telegram/Resources/icons/dialogs/dialogs_sending.png")
        } else if name.starts_with("input_") {
            source.join(format!("Telegram/Resources/icons/chat/{name}.png"))
        } else if name == "dialogs_menu" {
            source.join("Telegram/Resources/icons/dialogs/dialogs_menu.png")
        } else if name == "menu_settings" {
            source.join("Telegram/Resources/icons/menu_settings.png")
        } else if name.starts_with("intro_") {
            source.join(format!("Telegram/Resources/icons/{name}.png"))
        } else {
            source.join(format!("Telegram/Resources/icons/intro_{name}@2x.png"))
        };
        let catalog =
            if let Ok(relative) = path.strip_prefix(source.join("Telegram/Resources/icons")) {
                PathBuf::from("assets/tdesktop/icons/app").join(relative)
            } else {
                PathBuf::from("assets/tdesktop/icons/ui").join(
                    path.strip_prefix(source.join("Telegram/lib_ui/icons"))
                        .unwrap(),
                )
            };
        let cover = [
            "left",
            "right",
            "plane_trace",
            "plane_inner",
            "plane_outer",
            "plane_top",
        ]
        .contains(&name);
        for scale in 1..=if cover { 1 } else { 3 } {
            let candidate = if scale == 1 {
                catalog.clone()
            } else {
                let stem = catalog.file_stem().unwrap().to_string_lossy();
                catalog.with_file_name(format!("{stem}@{scale}x.png"))
            };
            let input = if candidate.exists() {
                candidate
            } else if !catalog.exists() {
                let stem = catalog.file_stem().unwrap().to_string_lossy();
                let stem = stem
                    .rsplit_once('-')
                    .filter(|(_, size)| {
                        size.split_once('x').is_some_and(|(w, h)| {
                            w.parse::<u32>().is_ok() && h.parse::<u32>().is_ok()
                        })
                    })
                    .map(|(stem, _)| stem)
                    .unwrap_or(&stem);
                catalog.with_file_name(format!("{stem}.svg"))
            } else {
                catalog.clone()
            };
            println!("cargo:rerun-if-changed={}", input.display());
            let mask = if input.extension().is_some_and(|ext| ext == "svg") {
                let svg = std::fs::read(input).unwrap();
                let tree =
                    resvg::usvg::Tree::from_data(&svg, &resvg::usvg::Options::default()).unwrap();
                let requested = path
                    .file_stem()
                    .unwrap()
                    .to_string_lossy()
                    .rsplit_once('-')
                    .and_then(|(_, size)| {
                        size.split_once('x')
                            .and_then(|(w, _)| w.parse::<u32>().ok())
                    });
                let edge = requested.unwrap_or(if name.starts_with("kit_profile_") {
                    23
                } else {
                    24
                }) * scale;
                let mut pixels = resvg::tiny_skia::Pixmap::new(edge, edge).unwrap();
                let transform = resvg::tiny_skia::Transform::from_scale(
                    edge as f32 / tree.size().width(),
                    edge as f32 / tree.size().height(),
                );
                resvg::render(&tree, transform, &mut pixels.as_mut());
                image::GrayImage::from_fn(edge, edge, |x, y| {
                    image::Luma([pixels.pixel(x, y).unwrap().alpha()])
                })
            } else {
                image::open(input)
                    .expect("Telegram Desktop UI mask")
                    .into_luma8()
            };
            let mut pixels = color.to_be_bytes();
            let opacity = u16::from(pixels[3]);
            let mut icon = RgbaImage::from_fn(mask.width(), mask.height(), |x, y| {
                pixels[3] = ((u16::from(mask.get_pixel(x, y)[0]) * opacity + 127) / 255) as u8;
                Rgba(pixels)
            });
            if name == "viewer_previous" {
                image::imageops::flip_horizontal_in_place(&mut icon);
            }
            if name == "bubble_tail_out" {
                icon = image::imageops::flip_horizontal(&icon);
            }
            let suffix = if scale == 1 {
                String::new()
            } else {
                format!("@{scale}x")
            };
            icon.save(output.join(format!("{name}{suffix}.png")))
                .expect("Write UI mask");
        }
    }
}
