use crate::{Channel, ChartError, FieldType, MAX_POINTS, Mark, XValue, parse};

fn spec_with(mark: &str, x_type: &str, values: &str) -> String {
    format!(
        r#"{{"mark":{mark},"data":{{"values":{values}}},
        "encoding":{{"x":{{"field":"x","type":"{x_type}"}},"y":{{"field":"y","type":"quantitative"}}}}}}"#
    )
}

#[test]
fn each_mark_parses() {
    for (word, mark) in [
        ("bar", Mark::Bar),
        ("line", Mark::Line),
        ("area", Mark::Area),
        ("point", Mark::Point),
    ] {
        let spec = parse(&spec_with(
            &format!("\"{word}\""),
            "nominal",
            r#"[{"x":"a","y":1}]"#,
        ))
        .unwrap();
        assert_eq!(spec.mark, mark);
    }
    let object = parse(&spec_with(
        r#"{"type":"line"}"#,
        "nominal",
        r#"[{"x":"a","y":1}]"#,
    ));
    assert_eq!(object.unwrap().mark, Mark::Line);
}

#[test]
fn the_example_in_the_timeline_doc_parses() {
    let spec = parse(
        r#"{ "mark": "bar",
          "title": "Spend by month",
          "data": { "values": [ { "month": "Jan", "spend": 1240, "vendor": "A" }, { "month": "Feb", "spend": 980, "vendor": "B" } ] },
          "encoding": {
            "x": { "field": "month", "type": "ordinal", "title": "Month" },
            "y": { "field": "spend", "type": "quantitative", "title": "Spend", "unit": "€" },
            "color": { "field": "vendor" } } }"#,
    )
    .unwrap();
    assert_eq!(spec.title.as_deref(), Some("Spend by month"));
    assert_eq!(spec.x.kind, FieldType::Ordinal);
    assert_eq!(spec.y.label(), "Spend (€)");
    assert_eq!(spec.color.as_deref(), Some("vendor"));
    assert_eq!(spec.points.len(), 2);
    assert_eq!(spec.points[1].series.as_deref(), Some("B"));
}

#[test]
fn unknown_keys_are_ignored() {
    let spec = parse(
        r#"{"$schema":"https://vega.github.io/schema/vega-lite/v5.json","mark":"point",
        "width":400,"data":{"values":[{"x":1,"y":2,"extra":true}],"name":"t"},
        "encoding":{"x":{"field":"x","type":"quantitative","axis":{"grid":false}},
        "y":{"field":"y","type":"quantitative","scale":{"zero":false}},"size":{"value":3}}}"#,
    )
    .unwrap();
    assert_eq!(spec.points[0].x, XValue::Number(1.0));
}

#[test]
fn dates_parse_in_every_form_a_temporal_field_takes() {
    let values = r#"[{"x":"2026-03-01","y":1},{"x":"2026-03-01T12:00:00Z","y":2},
        {"x":"2026-03-01T12:00:00","y":3},{"x":"2026-03","y":4},{"x":"2026","y":5},
        {"x":1772366400000,"y":6}]"#;
    let spec = parse(&spec_with("\"line\"", "temporal", values)).unwrap();
    let millis: Vec<f64> = spec
        .points
        .iter()
        .filter_map(|point| point.x.position())
        .collect();
    let day = 1_772_323_200_000.0;
    assert_eq!(
        millis,
        [
            day,
            day + 43_200_000.0,
            day + 43_200_000.0,
            day,
            1_767_225_600_000.0,
            1_772_366_400_000.0
        ]
    );
}

#[test]
fn bad_json_is_an_error() {
    assert!(matches!(parse("{\"mark\": ]"), Err(ChartError::Json(_))));
    assert_eq!(parse("[1, 2]"), Err(ChartError::NotAnObject));
}

#[test]
fn a_missing_or_unknown_mark_is_an_error() {
    let values = r#"[{"x":"a","y":1}]"#;
    assert_eq!(
        parse(&spec_with("\"pie\"", "nominal", values)),
        Err(ChartError::UnknownMark("pie".to_owned()))
    );
    assert_eq!(
        parse(r#"{"data":{"values":[{"x":1}]}}"#),
        Err(ChartError::MissingMark)
    );
}

#[test]
fn a_missing_encoding_is_an_error() {
    let no_y = r#"{"mark":"bar","data":{"values":[{"x":"a"}]},"encoding":{"x":{"field":"x","type":"nominal"}}}"#;
    assert_eq!(parse(no_y), Err(ChartError::MissingEncoding(Channel::Y)));
    let none = r#"{"mark":"bar","data":{"values":[{"x":"a"}]}}"#;
    assert_eq!(parse(none), Err(ChartError::MissingEncoding(Channel::X)));
    let no_field =
        r#"{"mark":"bar","data":{"values":[{"x":"a"}]},"encoding":{"x":{"type":"nominal"}}}"#;
    assert_eq!(parse(no_field), Err(ChartError::MissingField(Channel::X)));
    let no_type = r#"{"mark":"bar","data":{"values":[{"x":"a"}]},"encoding":{"x":{"field":"x"}}}"#;
    assert_eq!(parse(no_type), Err(ChartError::MissingType(Channel::X)));
}

#[test]
fn an_unknown_type_or_a_y_that_isnt_quantitative_is_an_error() {
    assert_eq!(
        parse(&spec_with("\"bar\"", "geojson", r#"[{"x":"a","y":1}]"#)),
        Err(ChartError::UnknownType {
            channel: Channel::X,
            found: "geojson".to_owned()
        })
    );
    let nominal_y = r#"{"mark":"bar","data":{"values":[{"x":"a","y":"b"}]},
        "encoding":{"x":{"field":"x","type":"nominal"},"y":{"field":"y","type":"nominal"}}}"#;
    assert_eq!(parse(nominal_y), Err(ChartError::YNotQuantitative));
}

#[test]
fn missing_or_empty_data_is_an_error() {
    let no_data = r#"{"mark":"bar","encoding":{}}"#;
    assert_eq!(parse(no_data), Err(ChartError::MissingData));
    assert_eq!(
        parse(&spec_with("\"bar\"", "nominal", "[]")),
        Err(ChartError::NoPoints)
    );
    assert_eq!(
        parse(&spec_with("\"bar\"", "nominal", "[1]")),
        Err(ChartError::RowNotAnObject { row: 0 })
    );
}

#[test]
fn more_than_a_thousand_points_is_an_error() {
    let row = r#"{"x":"a","y":1}"#;
    let at_most = format!("[{}]", vec![row; MAX_POINTS].join(","));
    assert!(parse(&spec_with("\"bar\"", "nominal", &at_most)).is_ok());
    let too_many = format!("[{}]", vec![row; MAX_POINTS + 1].join(","));
    assert_eq!(
        parse(&spec_with("\"bar\"", "nominal", &too_many)),
        Err(ChartError::TooManyPoints {
            count: 1_001,
            max: MAX_POINTS
        })
    );
}

#[test]
fn a_quantitative_value_that_isnt_a_number_is_an_error() {
    assert_eq!(
        parse(&spec_with(
            "\"bar\"",
            "nominal",
            r#"[{"x":"a","y":1},{"x":"b","y":"12"}]"#
        )),
        Err(ChartError::NotANumber {
            row: 1,
            field: "y".to_owned()
        })
    );
    assert_eq!(
        parse(&spec_with(
            "\"line\"",
            "quantitative",
            r#"[{"x":"one","y":1}]"#
        )),
        Err(ChartError::NotANumber {
            row: 0,
            field: "x".to_owned()
        })
    );
    assert_eq!(
        parse(&spec_with(
            "\"line\"",
            "temporal",
            r#"[{"x":"soon","y":1}]"#
        )),
        Err(ChartError::NotADate {
            row: 0,
            field: "x".to_owned()
        })
    );
    assert_eq!(
        parse(&spec_with("\"bar\"", "nominal", r#"[{"x":"a","y":null}]"#)),
        Err(ChartError::MissingValue {
            row: 0,
            field: "y".to_owned()
        })
    );
}

#[test]
fn bands_of_numbers_sort_and_bands_of_names_keep_their_order() {
    let names = parse(&spec_with(
        "\"bar\"",
        "nominal",
        r#"[{"x":"b","y":1},{"x":"a","y":1},{"x":"b","y":2}]"#,
    ))
    .unwrap();
    assert_eq!(
        names.bands(),
        [
            XValue::Category("b".to_owned()),
            XValue::Category("a".to_owned())
        ]
    );
    let numbers = parse(&spec_with(
        "\"bar\"",
        "quantitative",
        r#"[{"x":3,"y":1},{"x":1,"y":1}]"#,
    ))
    .unwrap();
    assert_eq!(numbers.bands(), [XValue::Number(1.0), XValue::Number(3.0)]);
}

#[test]
fn no_input_panics() {
    let inputs = [
        "",
        "null",
        "\"chart\"",
        r#"{"mark":1}"#,
        r#"{"mark":"bar","data":{"values":{}}}"#,
        r#"{"mark":"bar","data":{"values":[{}]},"encoding":{"x":1,"y":[]}}"#,
        r#"{"mark":"line","data":{"values":[{"x":1e308,"y":-1e308},{"x":-1e308,"y":1e308}]},
           "encoding":{"x":{"field":"x","type":"quantitative"},"y":{"field":"y","type":"quantitative"}}}"#,
    ];
    for input in inputs {
        if let Ok(spec) = parse(input) {
            let _ = crate::to_svg(
                &spec,
                &crate::Palette {
                    text: "black".to_owned(),
                    text_dark: None,
                    series: Vec::new(),
                },
                10.0,
                10.0,
            );
        }
    }
}

#[test]
fn a_spec_that_stops_part_way_is_unfinished_not_wrong() {
    assert_eq!(parse("{\"mark\": "), Err(ChartError::Unfinished));
    assert_eq!(
        parse("{\"mark\": \"bar\", \"data\": {\"values\": [{"),
        Err(ChartError::Unfinished)
    );
}

#[test]
fn a_band_names_the_wall_clock_the_spec_wrote_and_keeps_seconds_as_written() {
    let band = |text: &str| {
        XValue::Time {
            millis: 0.0,
            text: text.to_owned(),
        }
        .moment()
    };
    let wall = chrono::NaiveDate::from_ymd_opt(2026, 3, 1)
        .and_then(|day| day.and_hms_opt(0, 0, 0))
        .unwrap();
    assert_eq!(
        band("2026-03-01T00:00:00+02:00"),
        Some(crate::Moment::DayAndTime(wall))
    );
    assert_eq!(band("2026-03-01T12:00:05Z"), None);
    assert_eq!(band("2026-03-01T12:00:10"), None);
    assert_eq!(band("2026-03-01T12:00:00.125Z"), None);
    assert_eq!(band("2026-03-01T12:00:00.875Z"), None);
}
