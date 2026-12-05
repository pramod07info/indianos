#[path="../../../rust/kernel_core/src/gui_protocol.rs"]
mod gui_protocol;
#[path="../../../rust/kernel_core/src/pixel_protocol.rs"]
mod pixel_protocol;
#[path="../src/desktop_pixels.rs"]
mod raster;
#[path="../src/software_surface_probe.rs"]
mod software_surface;
#[path="../src/files_read_lease.rs"]
mod files_read_lease;
use raster::State;
use gui_protocol::{FILL,TEXT,REPLACE_TEXT};
fn command(window:u32,operation:u32,x:u16,y:u16,w:u16,h:u16,color:u32,text:&[u8])->[u8;64]{
 let mut b=[0u8;64];b[..4].copy_from_slice(b"R29U");b[4..8].copy_from_slice(&1u32.to_le_bytes());
 b[8..12].copy_from_slice(&window.to_le_bytes());b[12..16].copy_from_slice(&operation.to_le_bytes());
 for (at,value) in [(16,x),(18,y),(20,w),(22,h)]{b[at..at+2].copy_from_slice(&value.to_le_bytes());}
 b[24..28].copy_from_slice(&color.to_le_bytes());b[32..32+text.len()].copy_from_slice(text);b
}
#[test]fn app_rows_retain_fill_and_replace_short_text_without_stale_glyphs(){
 let mut state=State::new(1);
 let fill=command(1,FILL,0,0,60,20,0x123456,b"");
 assert!(state.prepare(&fill).is_some());
 let text=command(1,TEXT,0,0,48,14,0xffffff,b"LONG");
 assert!(state.prepare(&text).is_some());
 let mut old=[0;60];assert!(state.row(0,0,&mut old));
 assert!(old[..48].iter().any(|&p|p==0xffff_ffff));
 let replace=command(1,REPLACE_TEXT,0,0,48,14,0xffffff,b"A");
 assert!(state.prepare(&replace).is_some());
 let mut row=[0;60];assert!(state.row(0,0,&mut row));
 assert!(row[12..].iter().all(|&p|p==0xff12_3456));
 assert!(row[..12].iter().any(|&p|p==0xffff_ffff));
}
#[test]fn app_models_are_private_and_invalid_batches_preserve_old_pixels(){
 let mut first=State::new(1);let mut second=State::new(2);
 assert!(first.prepare(&command(1,FILL,2,2,3,3,0x112233,b"")).is_some());
 assert!(second.prepare(&command(2,FILL,2,2,3,3,0x445566,b"")).is_some());
 let mut a=[0;8];let mut b=[0;8];
 assert!(first.row(0,2,&mut a));assert!(second.row(0,2,&mut b));
 assert_eq!(a[0],0);assert_eq!(a[2],0xff11_2233);assert_eq!(b[2],0xff44_5566);
 for bad in [command(2,FILL,0,0,1,1,0,b""),command(1,FILL,767,0,2,1,0,b""),
             command(1,REPLACE_TEXT,0,0,12,14,0,b"X")]{assert!(first.prepare(&bad).is_none());}
 let mut after=[0;8];assert!(first.row(0,2,&mut after));assert_eq!(after,a);
 assert!(!first.row(768,0,&mut [0]));assert!(!first.row(0,768,&mut [0]));
 assert!(!first.row(0,0,&mut [0;257]));assert!(!first.row(0,0,&mut []));
}

#[test]
fn canvas_raster_crosses_pages_preserving_padding_and_undamaged_pixels() {
 let mut state = State::new(1);
 let dirty = state.prepare(&command(1,FILL,15,2,270,4,0x123456,b"")).unwrap();
 let stride = 320;
 let mut canvas = vec![0xdecafbad; stride * 8];
 assert!(state.raster_canvas(dirty, &mut canvas, stride));
 for (y, row) in canvas.chunks_exact(stride).enumerate() {
  for (x, &pixel) in row.iter().enumerate() {
   let expected = if (2..6).contains(&y) && (15..285).contains(&x) {
    0xff12_3456
   } else {
    0xdecafbad
   };
   assert_eq!(pixel, expected, "at ({x}, {y})");
  }
 }
 let before = canvas.clone();
 assert!(!state.raster_canvas(dirty, &mut canvas, 284));
 assert!(!state.raster_canvas(dirty, &mut canvas[..stride * 5], stride));
 assert_eq!(canvas, before);
}

#[test]
fn software_renderer_samples_match_native_pixel_words() {
    use software_surface::write_opaque_rgb_span;
    use pixel_protocol::{NATIVE_CANVAS_HEIGHT as H, NATIVE_CANVAS_WIDTH as W};

    let mut canvas = vec![0; W * H];
    let colors = [[0xff, 0, 0], [0, 0xff, 0], [0, 0, 0xff], [0x12, 0x34, 0x56], [0, 0, 0]];
    write_opaque_rgb_span(&mut canvas, 2, 12, &colors).unwrap();
    let from = 12 * W + 2;
    assert_eq!(&canvas[from..from + colors.len()], &[0xffff_0000, 0xff00_ff00, 0xff00_00ff, 0xff12_3456, 0xff00_0000]);
    assert!(canvas[..from].iter().all(|&p| p == 0));
    assert!(canvas[from + colors.len()..].iter().all(|&p| p == 0));
    // Opaque black is represented by 0xff000000, not an uncovered zero pixel.
    assert_ne!(canvas[from + 4], 0);
}

#[test]
fn software_renderer_rejects_invalid_spans_before_touching_the_canvas() {
    use software_surface::{write_opaque_rgb_span, RowError};
    use pixel_protocol::{NATIVE_CANVAS_HEIGHT as H, NATIVE_CANVAS_WIDTH as W};

    let mut canvas = vec![0xffa0_b0_c0; W * H];
    let before = canvas.clone();
    for (x, y, colors) in [
        (W, 0, &[[1, 2, 3]][..]),
        (0, H, &[[1, 2, 3]][..]),
        (W - 1, 0, &[[1, 2, 3]; 2][..]),
        (0, 0, &[][..]),
        (usize::MAX, usize::MAX, &[[1, 2, 3]][..]),
    ] {
        assert_eq!(write_opaque_rgb_span(&mut canvas, x, y, colors), Err(RowError::OutsideCanvas));
        assert_eq!(canvas, before);
    }
    assert_eq!(write_opaque_rgb_span(&mut canvas[..W * H - 1], 0, 0, &[[7, 8, 9]]), Err(RowError::WrongCanvasSize));
    assert_eq!(canvas, before);
    let mut oversized = vec![0; W * H + 1];
    assert_eq!(write_opaque_rgb_span(&mut oversized, 0, 0, &[[7, 8, 9]]), Err(RowError::WrongCanvasSize));
    assert!(oversized.iter().all(|&p| p == 0));
}

#[test]
fn software_renderer_accepts_full_bottom_scanline_and_final_pixel() {
    use software_surface::write_opaque_rgb_span;
    use pixel_protocol::{NATIVE_CANVAS_HEIGHT as H, NATIVE_CANVAS_WIDTH as W};

    let mut canvas = vec![0; W * H];
    let row = [[1, 2, 3]; W];
    write_opaque_rgb_span(&mut canvas, 0, H - 1, &row).unwrap();
    write_opaque_rgb_span(&mut canvas, W - 1, H - 1, &[[5, 6, 7]]).unwrap();
    assert!(canvas[..W * (H - 1)].iter().all(|&p| p == 0));
    assert!(canvas[W * (H - 1)..W * H - 1].iter().all(|&p| p == 0xff01_0203));
    assert_eq!(canvas[W * H - 1], 0xff05_0607);
}
