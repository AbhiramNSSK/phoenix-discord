/// Procedural 32x32 RGBA Phoenix-styled Discord icon (indigo rounded square + crisp emblem).
pub fn app_icon_rgba(size: u32) -> (Vec<u8>, u32, u32) {
    let mut rgba = Vec::with_capacity((size * size * 4) as usize);
    let s = size as f32;
    let radius = s * 0.24;

    for y in 0..size {
        for x in 0..size {
            let px = x as f32 + 0.5;
            let py = y as f32 + 0.5;

            // Signed distance to rounded rectangle
            let cx = (px - s * 0.5).abs() - (s * 0.5 - radius);
            let cy = (py - s * 0.5).abs() - (s * 0.5 - radius);
            let out_x = cx.max(0.0);
            let out_y = cy.max(0.0);
            let dist = (out_x * out_x + out_y * out_y).sqrt() + cx.max(cy).min(0.0) - radius;

            if dist > 0.75 {
                rgba.extend_from_slice(&[0, 0, 0, 0]);
                continue;
            }

            // Anti-aliased edge alpha
            let edge_alpha = ((0.75 - dist) / 1.5).clamp(0.0, 1.0);

            // Gradient from #5865F2 (Discord blurple) to #E04F5F (Phoenix ember) bottom-right
            let t = ((px / s) * 0.55 + (py / s) * 0.45).clamp(0.0, 1.0);
            let mut r = 88.0 + (224.0 - 88.0) * t * 0.42;
            let mut g = 101.0 + (79.0 - 101.0) * t * 0.30;
            let mut b = 242.0 + (120.0 - 242.0) * t * 0.22;

            // Stylized flame/wing diamond + visor eyes in pure white
            let nx = (px - s * 0.5) / (s * 0.5);
            let ny = (py - s * 0.5) / (s * 0.5);

            // Outer badge silhouette (clean wing-rounded shape)
            let wing = (nx * nx) / 0.38 + (ny * ny) / 0.28 < 1.0
                && !(ny > 0.28 && nx.abs() < 0.22)
                && !(ny < -0.42 && nx.abs() > 0.28);

            // Crisp flame peak at top-center
            let flame = ny < -0.22 && ny > -0.62 && nx.abs() < (-ny - 0.16) * 0.48;

            // Cut-out visor eyes
            let left_eye = (nx + 0.22).powi(2) + (ny - 0.02).powi(2) < 0.015;
            let right_eye = (nx - 0.22).powi(2) + (ny - 0.02).powi(2) < 0.015;

            if (wing || flame) && !left_eye && !right_eye {
                r = 250.0;
                g = 250.0;
                b = 255.0;
            }

            rgba.push(r.clamp(0.0, 255.0) as u8);
            rgba.push(g.clamp(0.0, 255.0) as u8);
            rgba.push(b.clamp(0.0, 255.0) as u8);
            rgba.push((edge_alpha * 255.0) as u8);
        }
    }

    (rgba, size, size)
}
