use crate::error::ParseError;
use crate::types::{Dimension, GeometryType};

const POINT: &str = "POINT";
const LINESTRING: &str = "LINESTRING";
const POLYGON: &str = "POLYGON";
const MULTIPOINT: &str = "MULTIPOINT";
const MULTILINESTRING: &str = "MULTILINESTRING";
const MULTIPOLYGON: &str = "MULTIPOLYGON";
const GEOMETRYCOLLECTION: &str = "GEOMETRYCOLLECTION";

/// Every geometry type this crate reads, matched in this order.
const GEOMETRY_TYPES: [(&str, GeometryType); 7] = [
    (POINT, GeometryType::Point),
    (LINESTRING, GeometryType::LineString),
    (POLYGON, GeometryType::Polygon),
    (MULTIPOINT, GeometryType::MultiPoint),
    (MULTILINESTRING, GeometryType::MultiLineString),
    (MULTIPOLYGON, GeometryType::MultiPolygon),
    (GEOMETRYCOLLECTION, GeometryType::GeometryCollection),
];

/// Split the geometry type off the front of an uppercased WKT prefix.
///
/// Returns the modifiers that follow the type name, which is where the dimension is
/// written, e.g. `POINTZ ` gives `Z ` and `MULTIPOINT M ` gives `M `.
fn split_geometry_type(prefix: &str) -> Option<(GeometryType, &str)> {
    GEOMETRY_TYPES.iter().find_map(|(name, geometry_type)| {
        prefix
            .strip_prefix(name)
            .map(|modifiers| (*geometry_type, modifiers))
    })
}

/// Read the dimension from the modifiers that follow a geometry type name.
fn dimension_from_modifiers(modifiers: &str) -> Dimension {
    if modifiers.contains("ZM") {
        Dimension::XYZM
    } else if modifiers.contains("Z") {
        Dimension::XYZ
    } else if modifiers.contains("M") {
        Dimension::XYM
    } else {
        Dimension::XY
    }
}

/// Infer the geometry type and dimension from an input WKT string slice.
///
/// The dimension comes from the modifier that follows the geometry type name, so an `EMPTY`
/// geometry reports it too: `POINT Z EMPTY` is `XYZ`.
///
/// ```
/// use wkt::infer_type;
/// use wkt::types::{Dimension, GeometryType};
///
/// assert_eq!(
///     infer_type("POINT (10 20.1)").unwrap(),
///     (GeometryType::Point, Dimension::XY)
/// );
///
/// assert_eq!(
///     infer_type("POINT Z EMPTY").unwrap(),
///     (GeometryType::Point, Dimension::XYZ)
/// );
/// ```
pub fn infer_type(input: &str) -> Result<(GeometryType, Dimension), ParseError> {
    let input = input.trim_start();

    if let Some((prefix, _suffix)) = input.split_once("(") {
        let prefix = prefix.to_uppercase();
        let (geometry_type, modifiers) = split_geometry_type(&prefix)
            .ok_or_else(|| ParseError::UnsupportedPrefix(prefix.clone()))?;

        Ok((geometry_type, dimension_from_modifiers(modifiers)))
    } else {
        let input = input.to_uppercase();

        // Note that we need to split off "EMPTY" or else searching for M will always find the M in
        // EMPTY.
        let (head, _suffix) = input
            .split_once("EMPTY")
            .ok_or(ParseError::MissingOpenParenthesisNotEmpty)?;

        // Keep the error this returned before for text that runs straight into EMPTY with no
        // separator, e.g. `POINTEMPTY`.
        if !head.contains(' ') {
            return Err(ParseError::MissingWhitespaceBeforeEmpty);
        }

        // Look past the geometry type name so that the dimension is found whether it
        // follows the type directly (`POINTZ EMPTY`) or after any whitespace
        // (`POINT\tZ EMPTY`), not only after a single space. This also keeps the search for
        // M from matching the M in, say, MultiPoint.
        let (geometry_type, modifiers) = split_geometry_type(head)
            .ok_or_else(|| ParseError::UnsupportedPrefix(input.clone()))?;

        Ok((geometry_type, dimension_from_modifiers(modifiers)))
    }
}

#[cfg(test)]
mod test {
    use super::*;

    #[test]
    fn test_points() {
        assert_eq!(
            infer_type("POINT (10 20.1)").unwrap(),
            (GeometryType::Point, Dimension::XY)
        );
        assert_eq!(
            infer_type("POINT Z (10 20.1 5)").unwrap(),
            (GeometryType::Point, Dimension::XYZ)
        );
        assert_eq!(
            infer_type("POINT M (10 20.1 80)").unwrap(),
            (GeometryType::Point, Dimension::XYM)
        );
        assert_eq!(
            infer_type("POINT ZM (10 20.1 5 80)").unwrap(),
            (GeometryType::Point, Dimension::XYZM)
        );
    }

    #[test]
    fn test_with_leading_whitespace() {
        assert_eq!(
            infer_type(" POINT (10 20.1)").unwrap(),
            (GeometryType::Point, Dimension::XY)
        );

        assert_eq!(
            infer_type(" POINT EMPTY").unwrap(),
            (GeometryType::Point, Dimension::XY)
        );
    }

    #[test]
    fn lowercase_point() {
        assert_eq!(
            infer_type("point EMPTY").unwrap(),
            (GeometryType::Point, Dimension::XY)
        );
    }

    #[test]
    fn test_empty() {
        assert_eq!(
            infer_type("POINT EMPTY").unwrap(),
            (GeometryType::Point, Dimension::XY)
        );
        assert_eq!(
            infer_type("MULTIPOLYGON EMPTY").unwrap(),
            (GeometryType::MultiPolygon, Dimension::XY)
        );
        assert_eq!(
            infer_type("POINT Z EMPTY").unwrap(),
            (GeometryType::Point, Dimension::XYZ)
        );

        assert_eq!(
            infer_type("POINT M EMPTY").unwrap(),
            (GeometryType::Point, Dimension::XYM)
        );
        assert_eq!(
            infer_type("POINT ZM EMPTY").unwrap(),
            (GeometryType::Point, Dimension::XYZM)
        );
    }

    #[test]
    fn dimension_marker_need_not_follow_a_single_space() {
        // A tab is whitespace, so this is the same WKT as `POINT Z EMPTY`.
        assert_eq!(
            infer_type("POINT\tZ EMPTY").unwrap(),
            (GeometryType::Point, Dimension::XYZ)
        );
        // A marker attached to the type name is read by the parser, so it has to be
        // reported here as well.
        assert_eq!(
            infer_type("POINTZ EMPTY").unwrap(),
            (GeometryType::Point, Dimension::XYZ)
        );
        assert_eq!(
            infer_type("POINTZM EMPTY").unwrap(),
            (GeometryType::Point, Dimension::XYZM)
        );
        assert_eq!(
            infer_type("LINESTRINGM EMPTY").unwrap(),
            (GeometryType::LineString, Dimension::XYM)
        );
    }

    #[test]
    fn infer_type_agrees_with_the_parser_on_empty_geometries() {
        for text in [
            "POINT EMPTY",
            "POINT Z EMPTY",
            "POINT\tZ EMPTY",
            "POINTZ EMPTY",
            "POINTM EMPTY",
            "POINT ZM EMPTY",
            "POINTZM EMPTY",
            "LINESTRINGZ EMPTY",
            "POLYGON\tZM EMPTY",
            "MULTIPOINTM EMPTY",
            "MULTIPOLYGONZ EMPTY",
            "GEOMETRYCOLLECTIONZM EMPTY",
        ] {
            let parsed = text.parse::<crate::Wkt<f64>>().unwrap();
            assert_eq!(
                infer_type(text).unwrap().1,
                parsed.dimension(),
                "infer_type disagrees with parsing for {text:?}"
            );
        }
    }
}
