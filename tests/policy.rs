use liver::{Pause, crop};

#[test]
fn all_pause_combinations() {
    for mask in 0..16 {
        let state = Pause {
            manual: mask & 1 != 0,
            fullscreen: mask & 2 != 0,
            listed_game: mask & 4 != 0,
            target_lost: mask & 8 != 0,
        };
        assert_eq!(state.paused(), mask != 0);
    }
}

#[test]
fn center_crop() {
    assert_eq!(crop([100, 100], [200, 100]), Some([0.0, 0.25, 1.0, 0.5]));
    assert_eq!(crop([200, 100], [100, 100]), Some([0.25, 0.0, 0.5, 1.0]));
    assert_eq!(crop([100, 100], [200, 200]), Some([0.0, 0.0, 1.0, 1.0]));
    assert_eq!(crop([0, 100], [200, 100]), None);
    assert_eq!(crop([100, 0], [200, 100]), None);
    assert_eq!(crop([100, 100], [0, 100]), None);
    assert_eq!(crop([100, 100], [200, 0]), None);
}
