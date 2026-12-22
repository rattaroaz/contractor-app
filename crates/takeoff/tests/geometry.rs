use ca_takeoff::{
    Point, area_minus_holes, calibrate, convert_units, count_markers, parse_dxf_geometry, perimeter, polyline_length,
    real_length, shoelace_area,
};
use rust_decimal::Decimal;

#[test]
fn p3_t6_known_geometry() {
    let line = [Point::new(0.0, 0.0), Point::new(3.0, 4.0)];
    assert!((polyline_length(&line) - 5.0).abs() < 1e-9);
    let square = [
        Point::new(0.0, 0.0),
        Point::new(10.0, 0.0),
        Point::new(10.0, 10.0),
        Point::new(0.0, 10.0),
    ];
    assert!((shoelace_area(&square) - 100.0).abs() < 1e-9);
    assert!((perimeter(&square) - 40.0).abs() < 1e-9);
    let hole = vec![
        Point::new(2.0, 2.0),
        Point::new(4.0, 2.0),
        Point::new(4.0, 4.0),
        Point::new(2.0, 4.0),
    ];
    assert!((area_minus_holes(&square, &[hole]) - 96.0).abs() < 1e-9);
    assert_eq!(count_markers(&square), 4);
}

#[test]
fn p3_t7_calibration_fixture_dxf() {
    let dxf = include_str!("../../../fixtures/plans/sample.dxf");
    let (_layers, lines) = parse_dxf_geometry(dxf);
    let wall = lines.iter().find(|(_, pts)| pts.len() == 2).unwrap();
    let drawing = polyline_length(&wall.1);
    assert!((drawing - 10.0).abs() < 1e-9);
    let scale = calibrate(wall.1[0], wall.1[1], 10.0).unwrap();
    assert!((real_length(drawing, scale) - 10.0).abs() < 1e-9);
}

#[test]
fn unit_conversion_roofing_squares() {
    let sqft = convert_units(Decimal::from(200), "sqft", "sq").unwrap();
    assert_eq!(sqft, Decimal::from(2));
    let feet = convert_units(Decimal::from(12), "in", "ft").unwrap();
    assert_eq!(feet, Decimal::ONE);
}
