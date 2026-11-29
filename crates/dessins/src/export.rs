use crate::shapes::Shapes;
use nannou::prelude::*;
use svg::node::element::{path::Data, Path, SVG};

/// The export button, with what the last export did (or why it failed) next to it.
pub fn add_export_svg_button(ui: &mut egui::Ui, points: &Shapes, status: &mut Option<String>) {
    ui.horizontal(|ui| {
        if ui.button("export svg").clicked() {
            *status = Some(match export_svg(points) {
                Ok(done) => done,
                Err(error) => error,
            });
        }
        if let Some(status) = status {
            // cut to the room left so a long filename never widens the panel (hover shows it all)
            ui.add(egui::Label::new(status.as_str()).truncate());
        }
    });
}

pub fn svg_document(points: &Shapes) -> SVG {
    let mut document = SVG::new()
        .set("viewBox", "-360 -360 720 720")
        .set("width", "2000px")
        .set("height", "2000px");

    for shape in points.iter() {
        for segment in shape {
            let Some((first, rest)) = segment.split_first() else {
                continue;
            };
            let mut data = Data::new().move_to((first.x, -first.y));
            for point in rest {
                data = data.line_to((point.x, -point.y));
            }

            let path = Path::new()
                .set("fill", "none")
                .set("stroke", "black")
                .set("stroke-width", 2)
                .set("d", data);

            document = document.add(path);
        }
    }

    document
}

fn export_filename() -> String {
    format!("{}.svg", uuid::Uuid::new_v4())
}

/// Saves the drawing to a new file in the folder the app was started from.
#[cfg(not(target_arch = "wasm32"))]
pub fn export_svg(points: &Shapes) -> Result<String, String> {
    let filename = export_filename();
    svg::save(&filename, &svg_document(points))
        .map_err(|error| format!("couldn't save {filename}: {error}"))?;
    Ok(format!("saved {filename}"))
}

/// A browser has no folder to save into, so the drawing is handed to it as a download.
#[cfg(target_arch = "wasm32")]
pub fn export_svg(points: &Shapes) -> Result<String, String> {
    use wasm_bindgen::{JsCast, JsValue};

    let failed = |error: JsValue| format!("couldn't download the svg: {error:?}");
    let filename = export_filename();

    let parts = js_sys::Array::of1(&JsValue::from_str(&svg_document(points).to_string()));
    let options = web_sys::BlobPropertyBag::new();
    options.set_type("image/svg+xml");
    let blob =
        web_sys::Blob::new_with_str_sequence_and_options(&parts, &options).map_err(failed)?;
    let url = web_sys::Url::create_object_url_with_blob(&blob).map_err(failed)?;

    let window = web_sys::window().ok_or("couldn't download the svg: no window")?;
    let document = window
        .document()
        .ok_or("couldn't download the svg: no page to download from")?;
    let link: web_sys::HtmlAnchorElement = document
        .create_element("a")
        .map_err(failed)?
        .dyn_into()
        .map_err(|_| "couldn't download the svg: no link element".to_string())?;
    link.set_href(&url);
    link.set_download(&filename);
    link.click();

    // let the blob go once the download has surely started: revoking right after the click
    // can cancel it in some browsers
    let revoke = wasm_bindgen::closure::Closure::once_into_js(move || {
        let _ = web_sys::Url::revoke_object_url(&url);
    });
    window
        .set_timeout_with_callback_and_timeout_and_arguments_0(revoke.unchecked_ref(), 60_000)
        .map_err(failed)?;

    Ok(format!("downloaded {filename}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_stroke_becomes_one_path_and_empty_ones_none() {
        let mut points = Shapes::new();
        points.push(vec![
            vec![pt2(0.0, 0.0), pt2(10.0, 20.0)],
            vec![],
            vec![pt2(-5.0, 5.0), pt2(1.0, 1.0), pt2(2.0, -3.0)],
        ]);

        let svg = svg_document(&points).to_string();

        assert_eq!(svg.matches("<path").count(), 2, "{svg}");
        // y is flipped: nannou's y points up, svg's points down
        assert!(svg.contains("M0,-0 L10,-20"), "{svg}");
        assert!(svg.contains("M-5,-5 L1,-1 L2,3"), "{svg}");
    }
}
