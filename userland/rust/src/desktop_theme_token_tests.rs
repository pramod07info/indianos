//! Raw shell raster fingerprints recorded from main d88ca7a before token extraction.
//! These are host renderer tests, not QEMU evidence. Includes high-contrast overrides.
use super::*;
#[test]
fn theme_token_migration_preserves_exact_shell_pixels() {
    let masks = [0x00ff0000, 0x0000ff00, 0x000000ff];
    let cases = [CrystalLight, CrystalDark, MinimalPearl, AuroraNature, PrismNight, WorkgridFocus];
    for (width,height) in [(800u16,600u16),(1280,800)] {
        let frame = DesktopFrame {
            width, height, front: 1, launcher: false,
            windows: [
                WindowFrame {x:45,y:75,width:338,height:294,minimized:false},
                WindowFrame {x:width-374,y:height-359,width:338,height:294,minimized:false}
            ],
            pointer_x:width/2,pointer_y:height/2,
        };
        let mut policy = Manager::new(&frame.wire()).unwrap();
        let mut row = vec![0u32;width as usize];
        let mut result = [0;8];
        for (i,theme) in cases.into_iter().chain([CrystalLight,CrystalDark]).enumerate() {
            policy.theme=theme;
            policy.access=if i>=6 {HIGH_CONTRAST} else {0};
            let mut hash=0xcbf29ce484222325u64;
            for y in 0..height {
                policy.render_row(y,&mut row,masks,|_,_,_|Some(())).unwrap();
                for byte in row.iter().flat_map(|c|c.to_le_bytes()) {
                    hash=(hash^u64::from(byte)).wrapping_mul(0x100000001b3);
                }
            }
            result[i]=hash;
        }
        let expected = match (width,height) {
            (800,600) => [
                0xf725f66140bd9535, 0xf330583e379b2444, 0xf6526c80938071e2, 0x3b895fb061e9c2ba,
                0x6278e079e80fa008, 0x4f8f60f5b623aed0, 0xb7227a46dd3507c9, 0x92bdb3d8b09989d8,
            ],
            (1280,800) => [
                0xdbd4a211a9b5fd81, 0xe9a256b5ec48b44c, 0xa1ccc64108fed8ae, 0x06b85c03f72c1c9d,
                0x3a5cefba54b71093, 0x647c24b1db210934, 0xe22a95bf6f89204d, 0x861d30a574efea10,
            ],
            _ => unreachable!(),
        };
        assert_eq!(result, expected, "shell pixels changed at {width}x{height}");
    }
}
