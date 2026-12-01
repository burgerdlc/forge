//! CPU rendering of the actual egui mesh for layout verification without a desktop.
use super::*;
use std::collections::HashMap;

fn render(
    ctx: &egui::Context,
    output: egui::FullOutput,
    textures: &mut HashMap<egui::TextureId, egui::ColorImage>,
    size: [usize; 2],
    paint: bool,
) -> Vec<u8> {
    for (id, delta) in output.textures_delta.set {
        let image = match delta.image {
            egui::ImageData::Color(image) => (*image).clone(),
            egui::ImageData::Font(image) => egui::ColorImage {
                size: image.size,
                pixels: image.srgba_pixels(None).collect(),
            },
        };
        if let Some([x, y]) = delta.pos {
            let atlas = textures.get_mut(&id).unwrap();
            for row in 0..image.size[1] {
                let start = (y + row) * atlas.size[0] + x;
                atlas.pixels[start..start + image.size[0]]
                    .copy_from_slice(&image.pixels[row * image.size[0]..(row + 1) * image.size[0]]);
            }
        } else {
            textures.insert(id, image);
        }
    }
    if !paint { return Vec::new(); }
    let mut buffer = vec![0u8; size[0] * size[1] * 4];
    for pixel in buffer.chunks_exact_mut(4) {
        pixel.copy_from_slice(&[30, 31, 34, 255]);
    }
    let cross = |a: egui::Vec2, b: egui::Vec2| a.x * b.y - a.y * b.x;
    for primitive in ctx.tessellate(output.shapes, 1.0) {
        let egui::epaint::Primitive::Mesh(mesh) = primitive.primitive else {
            continue;
        };
        let texture = &textures[&mesh.texture_id];
        for triangle in mesh.indices.chunks_exact(3) {
            let v = [
                mesh.vertices[triangle[0] as usize],
                mesh.vertices[triangle[1] as usize],
                mesh.vertices[triangle[2] as usize],
            ];
            let area = cross(v[1].pos - v[0].pos, v[2].pos - v[0].pos);
            if area.abs() < 0.001 {
                continue;
            }
            let bounds = egui::Rect::from_points(&[v[0].pos, v[1].pos, v[2].pos])
                .intersect(primitive.clip_rect)
                .intersect(egui::Rect::from_min_max(
                    egui::Pos2::ZERO,
                    egui::pos2(size[0] as f32, size[1] as f32),
                ));
            for y in bounds.top().floor().max(0.0) as usize
                ..bounds.bottom().ceil().min(size[1] as f32) as usize
            {
                for x in bounds.left().floor().max(0.0) as usize
                    ..bounds.right().ceil().min(size[0] as f32) as usize
                {
                    let p = egui::pos2(x as f32 + 0.5, y as f32 + 0.5);
                    let weights = [
                        cross(v[1].pos - p, v[2].pos - p) / area,
                        cross(v[2].pos - p, v[0].pos - p) / area,
                        cross(v[0].pos - p, v[1].pos - p) / area,
                    ];
                    if weights.iter().any(|n| *n < -0.0001) {
                        continue;
                    }
                    let uv = v[0].uv.to_vec2() * weights[0]
                        + v[1].uv.to_vec2() * weights[1]
                        + v[2].uv.to_vec2() * weights[2];
                    let u = (uv.x * texture.size[0] as f32)
                        .floor()
                        .clamp(0.0, (texture.size[0] - 1) as f32)
                        as usize;
                    let t = (uv.y * texture.size[1] as f32)
                        .floor()
                        .clamp(0.0, (texture.size[1] - 1) as f32)
                        as usize;
                    let texel = texture.pixels[t * texture.size[0] + u].to_array();
                    let mut source = [0.0; 4];
                    for c in 0..4 {
                        source[c] = (0..3)
                            .map(|i| v[i].color.to_array()[c] as f32 * weights[i])
                            .sum::<f32>()
                            * texel[c] as f32
                            / 255.0;
                    }
                    let dst = &mut buffer[(y * size[0] + x) * 4..][..4];
                    for c in 0..3 {
                        dst[c] = (source[c] + dst[c] as f32 * (1.0 - source[3] / 255.0))
                            .clamp(0.0, 255.0) as u8;
                    }
                }
            }
        }
    }
    buffer
}

#[test]
#[ignore = "renders the complete source Ferrite UI/editor; requires FORGE_TEST_EXISTING_PROJECT and FORGE_PREVIEW_PATH"]
fn full_editor_preview() {
    let root=PathBuf::from(std::env::var_os("FORGE_TEST_EXISTING_PROJECT").unwrap());
    let output=PathBuf::from(std::env::var_os("FORGE_PREVIEW_PATH").unwrap());
    let ctx=egui::Context::default(); egui_extras::install_image_loaders(&ctx);
    let download_preview = std::env::var_os("FORGE_PREVIEW_DOWNLOAD").is_some();
    let mut app=FerriteApp::with_context(ctx.clone(),if download_preview { None } else { Some(root.clone()) });
    if download_preview {
        app.root = Some(root.clone());
        app.gradle_progress = Some(ferrite_core::launcher::Progress { message: "Загрузка: gradle-9.5.1-bin.zip · 60%".into(), fraction: Some(0.6) });
        let (_tx, rx) = std::sync::mpsc::channel();
        app.build_tool.loading = Some(rx);
    }
    let mode = std::env::var("FORGE_PREVIEW_MODE").unwrap_or_else(|_| "editor".into());
    let file = std::env::var_os("FORGE_PREVIEW_FILE").map(PathBuf::from)
        .unwrap_or_else(|| root.join("src/com/example/Main.java"));
    assert!(app.open_file(&file), "preview source must exist");
    app.show_build_tool = download_preview;
    app.show_bottom = download_preview;
    if mode == "history" {
        let tab = &mut app.tabs[app.active];
        tab.text.push_str("\n// Saved revision for the local history demonstration.\n");
        tab.save().expect("save real demo revision");
        app.open_file_history();
    }
    if mode == "structure" { app.open_project_structure(); }
    let size=[1440,900]; let mut textures=HashMap::new(); let mut pixels=vec![];
    for i in 0..12 {
        let out=ctx.run(egui::RawInput { screen_rect:Some(egui::Rect::from_min_size(egui::Pos2::ZERO,egui::vec2(size[0] as f32,size[1] as f32))),time:Some(i as f64*0.1),..Default::default() },|ctx| {
            app.draw_preview(ctx);
            if mode == "history" { app.file_history_window(ctx); }
            if mode == "structure" { app.project_structure(ctx, &theme::current()); }
        });
        pixels=render(&ctx,out,&mut textures,size,i == 11);
    }
    let mut encoder=png::Encoder::new(std::fs::File::create(output).unwrap(),size[0] as u32,size[1] as u32); encoder.set_color(png::ColorType::Rgba); encoder.set_depth(png::BitDepth::Eight); encoder.write_header().unwrap().write_image_data(&pixels).unwrap();
}
