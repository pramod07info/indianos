#[path="../../../rust/kernel_core/src/gui_protocol.rs"]
mod gui_protocol;
#[path="../../../rust/kernel_core/src/pixel_protocol.rs"]
mod pixel_protocol;
#[path="../src/ui/shared/desktop_pixels.rs"]
mod raster;
#[path="../src/ui/shared/software_surface_probe.rs"]
mod software_surface;
#[path="../src/ui/files/files_read_lease.rs"]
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

#[test]
fn software_renderer_decodes_rgb565_including_midtones_and_opaque_black() {
    use software_surface::{apply_patches, Patch, Rect, Samples, Source};
    use pixel_protocol::{NATIVE_CANVAS_HEIGHT as H, NATIVE_CANVAS_WIDTH as W};

    let samples = [0xf800, 0x07e0, 0x001f, 0x8410, 0];
    let source = Source::new(Samples::Rgb565(&samples), 5, 1, 5).unwrap();
    let mut canvas = vec![0; W * H];
    let patch = Patch { source, crop: Rect { x: 0, y: 0, width: 5, height: 1 }, destination: (0, 0) };
    assert_eq!(apply_patches(&mut canvas, &[patch]), Ok(Some(patch.crop)));
    assert_eq!(&canvas[..5], &[0xffff_0000, 0xff00_ff00, 0xff00_00ff, 0xff84_8284, 0xff00_0000]);
}

#[test]
fn software_renderer_crops_padded_rows_without_reading_padding_or_overwriting_neighbors() {
    use software_surface::{apply_patches, Patch, Rect, Samples, Source};
    use pixel_protocol::{NATIVE_CANVAS_HEIGHT as H, NATIVE_CANVAS_WIDTH as W};

    let samples = [
        [1, 2, 3], [4, 5, 6], [0xff, 0, 0],
        [7, 8, 9], [10, 11, 12],
    ];
    let source = Source::new(Samples::Rgb888(&samples), 2, 2, 3).unwrap();
    let mut canvas = vec![0; W * H];
    let patch = Patch { source, crop: Rect { x: 1, y: 0, width: 1, height: 2 }, destination: (W - 1, H - 2) };
    assert_eq!(apply_patches(&mut canvas, &[patch]), Ok(Some(Rect { x: W - 1, y: H - 2, width: 1, height: 2 })));
    assert_eq!(canvas[W * (H - 1) - 1], 0xff04_0506);
    assert_eq!(canvas[W * H - 1], 0xff0a_0b0c);
    assert_eq!(canvas.iter().filter(|&&p| p != 0).count(), 2);
    assert_eq!(apply_patches(&mut canvas, &[patch]), Ok(None));
    assert_eq!(apply_patches(&mut canvas, &[]), Ok(None));
}

#[test]
fn software_renderer_rejects_truncated_or_overflowing_source_layouts() {
    use software_surface::{RowError, Samples, Source};
    use pixel_protocol::NATIVE_CANVAS_WIDTH as W;
    let samples = Samples::Rgb565(&[0; 4]);
    for (w, h, pitch) in [(0, 1, 1), (W + 1, 1, W + 1), (2, 2, 1), (2, 2, 3), (1, 2, usize::MAX)] {
        assert!(matches!(Source::new(samples, w, h, pitch), Err(RowError::InvalidSource)));
    }
    assert!(Source::new(samples, 2, 2, 2).is_ok());
}

#[test]
fn software_renderer_validates_the_entire_batch_before_writing() {
    use software_surface::{apply_patches, Patch, Rect, RowError, Samples, Source, MAX_PATCHES};
    use pixel_protocol::{NATIVE_CANVAS_HEIGHT as H, NATIVE_CANVAS_WIDTH as W};
    let source = Source::new(Samples::Rgb565(&[0xffff]), 1, 1, 1).unwrap();
    let good = Patch { source, crop: Rect { x: 0, y: 0, width: 1, height: 1 }, destination: (2, 3) };
    let bad_target = Patch { destination: (W, 0), ..good };
    let bad_crop = Patch { crop: Rect { x: usize::MAX, width: 2, ..good.crop }, ..good };
    let mut canvas = vec![0xff00_0000; W * H];
    let before = canvas.clone();
    assert_eq!(apply_patches(&mut canvas, &[good, bad_target]), Err(RowError::OutsideCanvas));
    assert_eq!(apply_patches(&mut canvas, &[good, bad_crop]), Err(RowError::InvalidSource));
    assert_eq!(apply_patches(&mut canvas, &[good; MAX_PATCHES + 1]), Err(RowError::TooManyPatches));
    assert_eq!(apply_patches(&mut canvas[..W * H - 1], &[good]), Err(RowError::WrongCanvasSize));
    assert_eq!(canvas, before);
}

#[test]
fn software_renderer_applies_overlaps_in_slice_order_and_tracks_changed_pixels() {
    use software_surface::{apply_patches, Patch, Rect, Samples, Source};
    use pixel_protocol::{NATIVE_CANVAS_HEIGHT as H, NATIVE_CANVAS_WIDTH as W};
    let red = Source::new(Samples::Rgb565(&[0xf800]), 1, 1, 1).unwrap();
    let green = Source::new(Samples::Rgb888(&[[0, 0xff, 0]]), 1, 1, 1).unwrap();
    let black = Source::new(Samples::Rgb565(&[0]), 1, 1, 1).unwrap();
    let point = Rect { x: 0, y: 0, width: 1, height: 1 };
    let mut canvas = vec![0xff00_0000; W * H];
    let patches = [Patch { source: red, crop: point, destination: (2, 3) },
                   Patch { source: green, crop: point, destination: (2, 3) },
                   Patch { source: red, crop: point, destination: (5, 7) },
                   Patch { source: black, crop: point, destination: (30, 40) }];
    assert_eq!(apply_patches(&mut canvas, &patches), Ok(Some(Rect { x: 2, y: 3, width: 4, height: 5 })));
    assert_eq!(canvas[3 * W + 2], 0xff00_ff00);
    assert_eq!(canvas[7 * W + 5], 0xffff_0000);
    assert_eq!(canvas.iter().filter(|&&p| p != 0xff00_0000).count(), 2);
}

#[path="../src/ui/shared/files_browser_layout.rs"]
mod files_layout;

#[test]
fn browser_full_client_strip_masks_fallback_header_and_has_six_clear_gutters() {
    use files_layout::*;
    let mut commands = Vec::new();
    commands.push(gui_protocol::Command::parse(&command(1,FILL,0,0,320,OVERLAY_HEIGHT,0xf7faff,b"")).unwrap());
    for (y,label) in FIELD_ROWS.into_iter().zip([
        b"VIEW RECOVERY".as_slice(), b"J RETURN LAST LIST", b"NO SLOT TO RESTORE",
        b"SLOT RESTORE NOT APPLY", b"SESSION ONLY", b"PRESET RESTORED", b"TAB BACK",
    ]) {
        commands.push(gui_protocol::Command::parse(&command(1,TEXT,FIELD_X,y,FIELD_WIDTH,FIELD_HEIGHT,0x263550,label)).unwrap());
    }
    let dirty=raster::Dirty{x:0,y:0,width:320,height:OVERLAY_HEIGHT};
    let mut canvas=vec![0xff112233;320*134];
    let state=State::from_commands(1,&commands).unwrap();
    assert!(state.raster_canvas(dirty,&mut canvas,320));
    for y in 0..usize::from(OVERLAY_HEIGHT){
        assert!(canvas[y*320..y*320+18].iter().all(|&p|p==0xfff7faff));
        if y%16>=14 {
            assert!(canvas[y*320..(y+1)*320].iter().all(|&p|p==0xfff7faff));
        }
    }
    assert!(canvas[usize::from(OVERLAY_HEIGHT)*320..].iter().all(|&p|p==0xff112233));
    assert!(State::new(1).raster_canvas(dirty,&mut canvas,320));
    assert!(canvas[..usize::from(OVERLAY_HEIGHT)*320].iter().all(|&p|p==0));
    assert!(canvas[usize::from(OVERLAY_HEIGHT)*320..].iter().all(|&p|p==0xff112233));
}

#[test]
fn files_badge_canary_remains_available_with_shared_browser_geometry() {
    use files_layout::*;
    let mut badge=State::new(1);
    assert!(badge.prepare(&command(1,FILL,BADGE_X,OVERLAY_HEIGHT,BADGE_WIDTH,BADGE_HEIGHT,0x45967c,b"")).is_some());
    assert!(badge.prepare(&command(1,TEXT,18,BADGE_TEXT_Y,240,14,0xffffff,BADGE_LABEL)).is_some());
    let mut pixels=vec![0;320*134];
    assert!(badge.raster_canvas(raster::Dirty{x:0,y:OVERLAY_HEIGHT,width:320,height:BADGE_HEIGHT},&mut pixels,320));
    let mut browser=State::new(1);
    let dirty=browser.prepare(&command(1,FILL,0,0,320,OVERLAY_HEIGHT,0xf7faff,b"")).unwrap();
    assert!(browser.raster_canvas(dirty,&mut pixels,320));
    let y=usize::from(OVERLAY_HEIGHT);
    assert_eq!(pixels[y*320+14],0);
    assert!(pixels[y*320+15..y*320+15+257].iter().all(|&p|p==0xff45967c));
}

// The opt-in Slint compositor's exact scanline compression is pure Rust.
// Run its fail-closed codec checks in the existing host pixel suite.
#[path = "../../../experiments/slint-panel/src/row_cache.rs"]
mod slint_settings_row_cache;

// Independent previous pixel-wise definition; compare clipped and layered
// rows, including partially visible glyph pairs and their transparent gaps.
#[path="../../../rust/kernel_core/src/font5x7.rs"]
mod reference_font;
fn reference_row(commands:&[gui_protocol::Command],x:usize,y:usize,out:&mut[u32]){
 out.fill(0);
 for c in commands {
  if y<usize::from(c.y)||y>=usize::from(c.y)+usize::from(c.height){continue;}
  for (i,p) in out.iter_mut().enumerate(){
   let cx=x+i;
   if cx<usize::from(c.x)||cx>=usize::from(c.x)+usize::from(c.width){continue;}
   if c.operation==FILL{*p=0xff00_0000|c.rgb;continue;}
   let tx=cx-usize::from(c.x);let ty=y-usize::from(c.y);
   if tx/12>=usize::from(c.text_len)||tx%12>=10||ty>=14{continue;}
   if reference_font::glyph(c.text[tx/12])[ty/2]&(1<<(4-(tx%12)/2))!=0{*p=0xff00_0000|c.rgb;}
  }
 }
}
#[test]
fn retained_rows_match_pixelwise_reference_for_every_printable_glyph_and_clipped_span(){
 for group in (32u8..=126).collect::<Vec<_>>().chunks(24){
  let wires=[
   command(1,FILL,5,2,311,20,0x234567,b""),
   command(1,TEXT,9,4,300,17,0xfaf7f1,group),
   command(1,FILL,18,9,11,3,0,b""),
   command(1,TEXT,23,6,48,14,0x102030,b"z? A"),
  ];
  let cmds:Vec<_>=wires.iter().map(|w|gui_protocol::Command::parse(w).unwrap()).collect();
  let state=State::from_commands(1,&cmds).unwrap();
  for y in 0..24 {
   for x in [0,5,8,9,10,11,18,19,20,21,22,23,24,25,30,32,63,127,255,276,297,309,315,316,317,511,767]{
    for len in [1,2,3,7,10,12,13,31,64,256]{
     if x+len>raster::MAX_EXTENT as usize{continue;}
     let mut expected=vec![0;len];let mut actual=vec![0xdeadbeef;len];
     reference_row(&cmds,x,y,&mut expected);
     assert!(state.row(x as u16,y as u16,&mut actual));
     assert_eq!(actual,expected,"group={group:?} ({x},{y}) len={len}");
    }
   }
  }
 }
}

#[test]
fn canvas_scanline_matches_independent_reference_across_all_tile_boundaries(){
 let wires=[
  command(1,FILL,0,0,768,24,0x314159,b""),
  command(1,TEXT,247,3,288,17,0xffffff,b"TWENTY FOUR ASCII CHARS!"),
  command(1,TEXT,509,8,240,16,0xff0000,b"OVERLAP ACROSS TILES"),
  command(1,FILL,255,9,4,7,0,b""),
 ];
 let cmds:Vec<_>=wires.iter().map(|w|gui_protocol::Command::parse(w).unwrap()).collect();
 let state=State::from_commands(1,&cmds).unwrap();
 let stride=781;let sentinel=0xdecafbad;
 for (x,width) in [(0,768),(1,767),(251,515),(255,258),(512,256),(767,1)]{
  let mut canvas=vec![sentinel;stride*26];
  assert!(state.raster_canvas(raster::Dirty{x,y:1,width,height:23},&mut canvas,stride));
  for y in 0..26{
   let row=&canvas[y*stride..(y+1)*stride];
   let mut expected=vec![sentinel;stride];
   if (1..24).contains(&y){
    reference_row(&cmds,usize::from(x),y,&mut expected[usize::from(x)..usize::from(x+width)]);
   }
   assert_eq!(row,expected,"dirty ({x},{width}), row {y}");
  }
 }
 let mut tile=[0xdecafbad;257];
 assert!(!state.row(0,8,&mut tile));assert_eq!(tile,[0xdecafbad;257]);
}

#[test]
fn document_glyph_style_is_exactly_scoped_and_clears_on_legacy_replacement(){
    let mut terminal=State::new(2);
    let fill=command(2,FILL,0,0,320,240,0x142234,b"");
    terminal.prepare(&fill).unwrap();
    let text=command(2,TEXT,24,143,270,14,0xffffff,b"aA<");
    let dirty=terminal.prepare_document_text(&text).unwrap();
    let mut canvas=vec![0;320*240];
    assert!(terminal.raster_canvas(dirty,&mut canvas,320));
    let expected=[[0,0,14,1,15,17,15],[14,17,17,31,17,17,17],[1,2,4,8,4,2,1]];
    for (index,glyph) in expected.iter().enumerate(){
        for (row,mask) in glyph.iter().copied().enumerate(){
            for cell in 0..12{
                let ink=cell<10&&mask&(1<<(4-cell/2))!=0;
                for dy in 0..2{
                    let at=(143+row*2+dy)*320+24+index*12+cell;
                    assert_eq!(canvas[at],if ink{0xffff_ffff}else{0xff14_2234});
                }
            }
        }
    }
    let saved=canvas.clone();
    assert!(terminal.prepare_document_text(&command(2,TEXT,24,181,270,14,0xffffff,b"bad")).is_none());
    assert!(terminal.prepare_document_text(&command(2,FILL,24,143,270,14,0xffffff,b"")).is_none());
    assert!(State::new(1).prepare_document_text(&command(1,TEXT,24,143,270,14,0xffffff,b"a")).is_none());
    assert!(terminal.raster_canvas(dirty,&mut canvas,320));assert_eq!(canvas,saved);
    let legacy=terminal.prepare(&command(2,REPLACE_TEXT,24,143,270,14,0xffffff,b"a")).unwrap();
    assert!(terminal.raster_canvas(legacy,&mut canvas,320));
    // Native legacy uppercase A, then all old styled cells cleared.
    assert_eq!(&canvas[143*320+24..143*320+36],
               &[0xff14_2234,0xff14_2234,0xffff_ffff,0xffff_ffff,0xffff_ffff,0xffff_ffff,
                 0xffff_ffff,0xffff_ffff,0xff14_2234,0xff14_2234,0xff14_2234,0xff14_2234]);
    assert!(canvas[143*320+36..143*320+294].iter().all(|&pixel|pixel==0xff14_2234));
}

#[test]
fn private_document_selection_paints_only_selected_cells_and_clears_when_replaced(){
    let mut terminal=State::new(2);
    terminal.prepare(&command(2,FILL,0,0,320,240,0x142234,b"")).unwrap();
    let text=command(2,TEXT,24,143,270,14,0xffffff,b">Ab");
    let dirty=terminal.prepare_document_highlight(&text,(1<<2)|(1<<3)).unwrap();
    let mut canvas=vec![0;320*240];assert!(terminal.raster_canvas(dirty,&mut canvas,320));
    // Prefix and A maintain original canvas; b and selected LF blank use
    // contrast-safe blue underneath the same white case-sensitive glyph.
    for row in 143..157{
        assert!(canvas[row*320+24..row*320+48].iter().all(|p|matches!(*p,0xff142234|0xffffffff)));
        assert!(canvas[row*320+48..row*320+60].iter().all(|p|matches!(*p,0xff28557a|0xffffffff)));
        assert!(canvas[row*320+60..row*320+72].iter().all(|&p|p==0xff28557a));
        assert!(canvas[row*320+72..row*320+294].iter().all(|&p|p==0xff142234));
    }
    let old=canvas.clone();
    for bad in [1,1<<4,1<<22]{assert!(terminal.prepare_document_highlight(&text,bad).is_none());}
    assert!(terminal.prepare_document_highlight(&command(2,TEXT,24,123,270,14,0xffffff,b"heading"),2).is_none());
    assert!(State::new(1).prepare_document_highlight(&command(1,TEXT,24,143,270,14,0xffffff,b">Ab"),2).is_none());
    assert!(terminal.raster_canvas(dirty,&mut canvas,320));assert_eq!(canvas,old);
    let cleared=terminal.prepare_document_text(&command(2,REPLACE_TEXT,24,143,270,14,0xffffff,b">Ab")).unwrap();
    assert!(terminal.raster_canvas(cleared,&mut canvas,320));assert!(!canvas.contains(&0xff28557a));
}
