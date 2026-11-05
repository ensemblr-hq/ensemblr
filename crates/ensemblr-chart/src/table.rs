//! A chart's data as rows, for *View data*, and as tab-separated text, for
//! *Copy*.

use crate::spec::ChartSpec;
use crate::ticks::format_number;

/// A chart's data as a table: a column per encoding, a row per point.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Table {
    /// The columns' titles: `x`'s, `y`'s with its unit, then the `color`
    /// field's when there is one.
    pub header: Vec<String>,
    /// The points, in the spec's order, each with a cell per column.
    pub rows: Vec<Vec<String>>,
}

impl ChartSpec {
    /// The data as a table.
    #[must_use]
    pub fn table(&self) -> Table {
        let mut header = vec![self.x.label(), self.y.label()];
        header.extend(self.color.clone());
        let rows = self
            .points
            .iter()
            .map(|point| {
                let mut row = vec![point.x.text(), format_number(point.y)];
                row.extend(point.series.clone());
                row
            })
            .collect();
        Table { header, rows }
    }
}

/// The data as tab-separated text: the header, then a line per point, each
/// ending in a newline. A tab or line break inside a cell becomes a space.
#[must_use]
pub fn to_tsv(spec: &ChartSpec) -> String {
    let table = spec.table();
    let mut tsv = String::new();
    for row in std::iter::once(&table.header).chain(&table.rows) {
        let cells: Vec<String> = row
            .iter()
            .map(|cell| cell.replace(['\t', '\n', '\r'], " "))
            .collect();
        tsv.push_str(&cells.join("\t"));
        tsv.push('\n');
    }
    tsv
}

#[cfg(test)]
mod tests {
    use super::to_tsv;
    use crate::parse;

    #[test]
    fn the_tsv_has_a_header_and_a_line_per_point() {
        let spec = parse(
            r#"{"mark":"bar","data":{"values":[
                {"month":"Jan","spend":1240,"vendor":"Acme"},
                {"month":"Feb","spend":980.5,"vendor":"Tab\there"}]},
            "encoding":{"x":{"field":"month","type":"ordinal","title":"Month"},
            "y":{"field":"spend","type":"quantitative","title":"Spend","unit":"€"},
            "color":{"field":"vendor"}}}"#,
        )
        .unwrap();
        assert_eq!(
            to_tsv(&spec),
            "Month\tSpend (€)\tvendor\nJan\t1240\tAcme\nFeb\t980.5\tTab here\n"
        );
    }

    #[test]
    fn a_table_without_series_has_two_columns_named_after_the_fields() {
        let spec = parse(
            r#"{"mark":"point","data":{"values":[{"a":1,"b":2}]},
            "encoding":{"x":{"field":"a","type":"quantitative"},"y":{"field":"b","type":"quantitative"}}}"#,
        )
        .unwrap();
        let table = spec.table();
        assert_eq!(table.header, ["a", "b"]);
        assert_eq!(table.rows, [["1", "2"]]);
    }
}
