use super::*;
use crate::utils::meshcode::to_meshcode;

pub(crate) const DEFAULT_BBOX_ERROR_RATE: f64 = 0.01;

const MIN_LAT: f64 = 0.0;
const MAX_LAT: f64 = 66.66;
const MIN_LON: f64 = 100.0;
const MAX_LON: f64 = 180.0;
const SEARCH_EPSILON: f64 = 1e-10;
const TIE_BREAK_EPSILON: f64 = 1e-12;

#[derive(Clone, Copy, Debug)]
struct BoundingBox {
    min_lat: f64,
    max_lat: f64,
    min_lon: f64,
    max_lon: f64,
}

impl BoundingBox {
    fn width(self) -> f64 {
        self.max_lon - self.min_lon
    }

    fn height(self) -> f64 {
        self.max_lat - self.min_lat
    }
}

/// Convert a mesh polygon to the closest meshcode by comparing bounding boxes.
///
/// The polygon does not need to exactly overlap a mesh cell.
/// A default maximum relative bounding-box error of 1% is used.
pub fn to_meshcode_from_polygon(
    polygon_lat: &[f64],
    polygon_lon: &[f64],
    level: MeshLevel,
) -> Result<MeshCode> {
    to_meshcode_from_polygon_with_error_rate(
        polygon_lat,
        polygon_lon,
        level,
        DEFAULT_BBOX_ERROR_RATE,
    )
}

/// Convert a mesh polygon to the closest meshcode by comparing bounding boxes.
///
/// `max_error_rate` is a relative threshold (0.01 = 1%).
pub(crate) fn to_meshcode_from_polygon_with_error_rate(
    polygon_lat: &[f64],
    polygon_lon: &[f64],
    level: MeshLevel,
    max_error_rate: f64,
) -> Result<MeshCode> {
    if !max_error_rate.is_finite() || max_error_rate < 0.0 {
        return Err(JismeshError::InvalidMaxErrorRate(max_error_rate));
    }

    let polygon_bbox = polygon_bbox(polygon_lat, polygon_lon)?;
    let (unit_lat, unit_lon) = unit_lat_lon(level);

    let sw_code = meshcode_for_search_point(
        polygon_bbox.min_lat - unit_lat,
        polygon_bbox.min_lon - unit_lon,
        level,
    )?;
    let ne_code = meshcode_for_search_point(
        polygon_bbox.max_lat + unit_lat,
        polygon_bbox.max_lon + unit_lon,
        level,
    )?;
    let candidate_codes = to_envelope(&sw_code, &ne_code)?;

    let mut best_code = None;
    let mut best_error = f64::INFINITY;
    for code in candidate_codes {
        let candidate_bbox = mesh_bbox(&code)?;
        let error = bbox_error_rate(polygon_bbox, candidate_bbox, unit_lat, unit_lon);
        let should_replace = match best_code {
            None => true,
            Some(current) => {
                error < best_error
                    || ((error - best_error).abs() <= TIE_BREAK_EPSILON && code < current)
            }
        };

        if should_replace {
            best_code = Some(code);
            best_error = error;
        }
    }

    match best_code {
        Some(best_code) if best_error <= max_error_rate => Ok(best_code),
        _ => Err(JismeshError::NoMeshcodeWithinErrorRate {
            max_error_rate,
            closest_error: best_error,
        }),
    }
}

fn polygon_bbox(polygon_lat: &[f64], polygon_lon: &[f64]) -> Result<BoundingBox> {
    if polygon_lat.len() != polygon_lon.len() || polygon_lat.len() < 3 {
        return Err(JismeshError::InvalidPolygonCoordinates(
            polygon_lat.len(),
            polygon_lon.len(),
        ));
    }

    let mut min_lat = f64::INFINITY;
    let mut max_lat = f64::NEG_INFINITY;
    let mut min_lon = f64::INFINITY;
    let mut max_lon = f64::NEG_INFINITY;

    for (&lat, &lon) in polygon_lat.iter().zip(polygon_lon.iter()) {
        if !(MIN_LAT..=MAX_LAT).contains(&lat) || !(MIN_LON..=MAX_LON).contains(&lon) {
            return Err(JismeshError::PolygonCoordinateOutOfBounds { lat, lon });
        }

        min_lat = min_lat.min(lat);
        max_lat = max_lat.max(lat);
        min_lon = min_lon.min(lon);
        max_lon = max_lon.max(lon);
    }

    Ok(BoundingBox {
        min_lat,
        max_lat,
        min_lon,
        max_lon,
    })
}

fn meshcode_for_search_point(lat: f64, lon: f64, level: MeshLevel) -> Result<MeshCode> {
    let search_lat = lat.clamp(MIN_LAT, MAX_LAT - SEARCH_EPSILON);
    let search_lon = lon.clamp(MIN_LON, MAX_LON - SEARCH_EPSILON);
    Ok(to_meshcode(&[search_lat], &[search_lon], level)?[0])
}

fn mesh_bbox(meshcode: &MeshCode) -> Result<BoundingBox> {
    let sw = to_meshpoint(&[meshcode.value], &[0.0], &[0.0])?;
    let ne = to_meshpoint(&[meshcode.value], &[1.0], &[1.0])?;
    Ok(BoundingBox {
        min_lat: sw[0][0],
        max_lat: ne[0][0],
        min_lon: sw[1][0],
        max_lon: ne[1][0],
    })
}

fn bbox_error_rate(
    polygon_bbox: BoundingBox,
    candidate_bbox: BoundingBox,
    unit_lat: f64,
    unit_lon: f64,
) -> f64 {
    let edge_lat_error = ((polygon_bbox.min_lat - candidate_bbox.min_lat).abs() / unit_lat)
        .max((polygon_bbox.max_lat - candidate_bbox.max_lat).abs() / unit_lat);
    let edge_lon_error = ((polygon_bbox.min_lon - candidate_bbox.min_lon).abs() / unit_lon)
        .max((polygon_bbox.max_lon - candidate_bbox.max_lon).abs() / unit_lon);
    let size_lat_error = (polygon_bbox.height() - candidate_bbox.height()).abs() / unit_lat;
    let size_lon_error = (polygon_bbox.width() - candidate_bbox.width()).abs() / unit_lon;

    edge_lat_error
        .max(edge_lon_error)
        .max(size_lat_error)
        .max(size_lon_error)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::Path;

    fn bbox_to_polygon(bbox: BoundingBox) -> (Vec<f64>, Vec<f64>) {
        (
            vec![
                bbox.min_lat,
                bbox.max_lat,
                bbox.max_lat,
                bbox.min_lat,
                bbox.min_lat,
            ],
            vec![
                bbox.min_lon,
                bbox.min_lon,
                bbox.max_lon,
                bbox.max_lon,
                bbox.min_lon,
            ],
        )
    }

    fn extract_expected_meshcode(feature_line: &str) -> u64 {
        const MESH_KEY_PATTERN: &str = "\"\u{30e1}\u{30c3}\u{30b7}\u{30e5}\": \"";
        let start = feature_line
            .find(MESH_KEY_PATTERN)
            .unwrap_or_else(|| panic!("missing mesh property in feature line: {feature_line}"))
            + MESH_KEY_PATTERN.len();
        let end = feature_line[start..].find('"').unwrap_or_else(|| {
            panic!("missing mesh value terminator in feature line: {feature_line}")
        }) + start;
        feature_line[start..end]
            .parse::<u64>()
            .unwrap_or_else(|_| panic!("invalid meshcode value: {}", &feature_line[start..end]))
    }

    fn extract_polygon_coords(feature_line: &str) -> (Vec<f64>, Vec<f64>) {
        const COORDS_KEY: &str = "\"coordinates\":";
        let start = feature_line
            .find(COORDS_KEY)
            .unwrap_or_else(|| panic!("missing coordinates in feature line: {feature_line}"))
            + COORDS_KEY.len();

        let mut numbers = Vec::new();
        let mut token = String::new();
        for ch in feature_line[start..].chars() {
            if ch.is_ascii_digit() || ch == '.' || ch == '-' {
                token.push(ch);
            } else if !token.is_empty() {
                let value = token.parse::<f64>().unwrap_or_else(|_| {
                    panic!("invalid coordinate token in feature line: {feature_line}")
                });
                numbers.push(value);
                token.clear();
            }
        }
        if !token.is_empty() {
            let value = token
                .parse::<f64>()
                .unwrap_or_else(|_| panic!("invalid trailing coordinate token in feature line"));
            numbers.push(value);
        }

        assert!(
            numbers.len() >= 6 && numbers.len() % 2 == 0,
            "invalid coordinate count in feature line: {}",
            numbers.len()
        );

        let mut lat = Vec::with_capacity(numbers.len() / 2);
        let mut lon = Vec::with_capacity(numbers.len() / 2);
        for pair in numbers.chunks_exact(2) {
            lon.push(pair[0]);
            lat.push(pair[1]);
        }

        (lat, lon)
    }

    #[test]
    fn test_to_meshcode_from_polygon_exact_bbox() {
        let level = MeshLevel::Lv3;
        let expected = MeshCode::try_from(53393599).unwrap();
        let bbox = mesh_bbox(&expected).unwrap();
        let (polygon_lat, polygon_lon) = bbox_to_polygon(bbox);

        let result = to_meshcode_from_polygon(&polygon_lat, &polygon_lon, level);

        assert_eq!(result, Ok(expected));
    }

    #[test]
    fn test_to_meshcode_from_polygon_with_small_offset() {
        let level = MeshLevel::Lv3;
        let expected = MeshCode::try_from(53393599).unwrap();
        let bbox = mesh_bbox(&expected).unwrap();
        let (unit_lat, unit_lon) = unit_lat_lon(level);
        let offset_bbox = BoundingBox {
            min_lat: bbox.min_lat + unit_lat * 0.005,
            max_lat: bbox.max_lat + unit_lat * 0.005,
            min_lon: bbox.min_lon + unit_lon * 0.005,
            max_lon: bbox.max_lon + unit_lon * 0.005,
        };
        let (polygon_lat, polygon_lon) = bbox_to_polygon(offset_bbox);

        let result = to_meshcode_from_polygon(&polygon_lat, &polygon_lon, level);

        assert_eq!(result, Ok(expected));
    }

    #[test]
    fn test_to_meshcode_from_polygon_rejects_over_tolerance() {
        let level = MeshLevel::Lv3;
        let expected = MeshCode::try_from(53393599).unwrap();
        let bbox = mesh_bbox(&expected).unwrap();
        let (unit_lat, unit_lon) = unit_lat_lon(level);
        let offset_bbox = BoundingBox {
            min_lat: bbox.min_lat + unit_lat * 0.02,
            max_lat: bbox.max_lat + unit_lat * 0.02,
            min_lon: bbox.min_lon + unit_lon * 0.02,
            max_lon: bbox.max_lon + unit_lon * 0.02,
        };
        let (polygon_lat, polygon_lon) = bbox_to_polygon(offset_bbox);

        let result = to_meshcode_from_polygon(&polygon_lat, &polygon_lon, level);

        assert!(matches!(
            result,
            Err(JismeshError::NoMeshcodeWithinErrorRate { .. })
        ));
    }

    #[test]
    fn test_to_meshcode_from_polygon_custom_tolerance() {
        let level = MeshLevel::Lv3;
        let expected = MeshCode::try_from(53393599).unwrap();
        let bbox = mesh_bbox(&expected).unwrap();
        let (unit_lat, unit_lon) = unit_lat_lon(level);
        let offset_bbox = BoundingBox {
            min_lat: bbox.min_lat + unit_lat * 0.02,
            max_lat: bbox.max_lat + unit_lat * 0.02,
            min_lon: bbox.min_lon + unit_lon * 0.02,
            max_lon: bbox.max_lon + unit_lon * 0.02,
        };
        let (polygon_lat, polygon_lon) = bbox_to_polygon(offset_bbox);

        let result =
            to_meshcode_from_polygon_with_error_rate(&polygon_lat, &polygon_lon, level, 0.03);

        assert_eq!(result, Ok(expected));
    }

    #[test]
    fn test_to_meshcode_from_polygon_invalid_polygon() {
        let result = to_meshcode_from_polygon(&[35.0, 35.1], &[139.0], MeshLevel::Lv3);
        assert_eq!(result, Err(JismeshError::InvalidPolygonCoordinates(2, 1)));
    }

    #[test]
    fn test_to_meshcode_from_polygon_invalid_error_rate() {
        let result = to_meshcode_from_polygon_with_error_rate(
            &[35.0, 35.1, 35.2],
            &[139.0, 139.1, 139.2],
            MeshLevel::Lv3,
            -0.1,
        );
        assert_eq!(result, Err(JismeshError::InvalidMaxErrorRate(-0.1)));
    }

    #[test]
    fn test_geojson_fixture_feature_meshcodes() {
        let fixture_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("data/L03-a-21_4530.geojson");
        let fixture = std::fs::read_to_string(&fixture_path)
            .unwrap_or_else(|e| panic!("failed to read fixture {}: {e}", fixture_path.display()));

        let mut checked_features = 0usize;
        for (line_idx, line) in fixture.lines().enumerate() {
            if !line.contains("\"type\": \"Feature\"") {
                continue;
            }

            let expected_meshcode = extract_expected_meshcode(line);
            let (polygon_lat, polygon_lon) = extract_polygon_coords(line);
            let actual_meshcode =
                to_meshcode_from_polygon(&polygon_lat, &polygon_lon, MeshLevel::Lv3)
                    .unwrap_or_else(|err| {
                        panic!(
                            "line {} failed to convert polygon for expected meshcode {}: {err:?}",
                            line_idx + 1,
                            expected_meshcode
                        )
                    });

            assert_eq!(
                actual_meshcode.value,
                expected_meshcode,
                "line {}: expected {}, got {}",
                line_idx + 1,
                expected_meshcode,
                actual_meshcode
            );
            checked_features += 1;
        }

        assert_eq!(checked_features, 1900, "unexpected feature count");
    }
}
