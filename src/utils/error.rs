use super::MeshLevel;
use thiserror::Error;

#[derive(Error, Debug, PartialEq)]
pub enum JismeshError {
    #[error("Latitude {0} is out of bounds (0 <= lat < 66.66)")]
    LatitudeOutOfBounds(f64),
    #[error("Longitude {0} is out of bounds (100 <= lon < 180)")]
    LongitudeOutOfBounds(f64),

    #[error("Invalid meshcode: cannot determine level for {0}")]
    UnknownMeshLevelForCode(u64),
    #[error("Invalid meshcode at level {0}: {1}")]
    InvalidMeshcodeAtLevel(usize, u64),

    #[error("Invalid mesh level: {0}")]
    InvalidMeshLevel(usize),

    #[error("Invalid meshcode: {0} is not a valid meshcode")]
    InvalidMeshCode(String),

    #[error("{0} is not lower than {1}")]
    InvalidMeshLevelForLowerLevel(MeshLevel, MeshLevel),

    #[error("Unsupported mesh level conversion from {0} to {1}")]
    UnsupportedMeshLevelConversion(MeshLevel, MeshLevel),

    #[error(
        "Mismathed levels: the level must be the same for meshcode_sw and meshcode_ne {0} != {1}"
    )]
    MismatchedMeshLevels(MeshLevel, MeshLevel),

    #[error("Parse Error: {0}")]
    ParseError(#[from] strum::ParseError),

    #[error(
        "Invalid polygon coordinates: expected matching latitude/longitude lengths >= 3, got lat={0}, lon={1}"
    )]
    InvalidPolygonCoordinates(usize, usize),
    #[error(
        "Polygon coordinate out of bounds (0 <= lat <= 66.66, 100 <= lon <= 180): ({lat}, {lon})"
    )]
    PolygonCoordinateOutOfBounds { lat: f64, lon: f64 },
    #[error("Invalid max error rate: {0}; it must be finite and >= 0")]
    InvalidMaxErrorRate(f64),
    #[error(
        "No matching meshcode found within max error rate {max_error_rate}; closest error was {closest_error}"
    )]
    NoMeshcodeWithinErrorRate {
        max_error_rate: f64,
        closest_error: f64,
    },
}

pub type Result<T> = std::result::Result<T, JismeshError>;
