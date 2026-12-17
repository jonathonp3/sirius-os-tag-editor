#[test]
#[ignore = "live network check"]
fn searches_itunes_artwork() {
    let results = mira::artwork::search_album_art("Fleetwood Mac", "Rumours").unwrap();
    assert!(!results.is_empty(), "expected iTunes artwork results");
    for result in results {
        assert!(result.cover.width > 0);
        assert!(result.cover.height > 0);
        assert!(!result.cover.data.is_empty());
    }
}
