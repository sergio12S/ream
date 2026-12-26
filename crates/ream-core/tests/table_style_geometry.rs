mod common;
use ream_core::doc::parse_document;
use ream_core::model::{Doc, Table};
use ream_core::styles::parse_styles;
use ream_core::theme::Theme;
use std::collections::HashMap;

const STYLES: &str = r#"<w:styles xmlns:w="urn:w">
  <w:style w:type="table" w:styleId="Base" w:default="1">
    <w:tblPr><w:tblW w:type="pct" w:w="3000"/><w:tblInd w:type="dxa" w:w="0"/>
      <w:jc w:val="center"/><w:tblLayout w:type="fixed"/>
      <w:tblCellMar><w:left w:w="200"/><w:right w:w="100"/><w:top w:w="60"/><w:bottom w:w="60"/></w:tblCellMar>
      <w:tblBorders><w:top w:val="single" w:sz="16"/><w:left w:val="single" w:sz="4"/>
        <w:bottom w:val="single" w:sz="4"/><w:right w:val="single" w:sz="4"/>
        <w:insideH w:val="single" w:sz="8"/><w:insideV w:val="single" w:sz="4"/></w:tblBorders>
    </w:tblPr>
    <w:tblStylePr w:type="firstRow"><w:tblPr><w:tblInd w:w="9999"/>
      <w:tblCellMar><w:left w:w="9999"/></w:tblCellMar></w:tblPr>
      <w:tcPr><w:shd w:val="clear" w:fill="FF0000"/></w:tcPr>
    </w:tblStylePr>
  </w:style>
  <w:style w:type="table" w:styleId="Child"><w:basedOn w:val="Base"/>
    <w:tblPr><w:tblInd w:w="300"/><w:tblCellMar><w:left w:w="300"/></w:tblCellMar>
      <w:tblBorders><w:top w:val="nil"/><w:insideH w:val="none"/></w:tblBorders>
    </w:tblPr>
  </w:style>
  <w:style w:type="table" w:styleId="Grand"><w:basedOn w:val="Child"/>
    <w:tblPr><w:tblCellMar><w:end w:w="160"/></w:tblCellMar></w:tblPr>
  </w:style>
  <w:style w:type="table" w:styleId="Unrelated"><w:tblPr/><w:tblStylePr w:type="wholeTable"><w:tblPr><w:tblInd w:w="900"/></w:tblPr></w:tblStylePr></w:style>
</w:styles>"#;

fn table(pr: &str, inside: &str) -> String {
    format!(
        r#"<w:tbl><w:tblPr>{pr}</w:tblPr><w:tblGrid><w:gridCol w:w="3000"/></w:tblGrid>
    <w:tr><w:tc><w:p><w:r><w:t>A</w:t></w:r></w:p>{inside}</w:tc></w:tr></w:tbl>"#
    )
}

fn doc(body: &str) -> Doc {
    let theme = Theme::default();
    let styles = parse_styles(STYLES, &theme);
    parse_document(
        &format!(r#"<w:document xmlns:w="urn:w"><w:body>{body}</w:body></w:document>"#),
        &styles,
        &theme,
        &HashMap::new(),
    )
}

fn inherited_base(t: &Table) {
    assert_eq!(t.indent, Some(0.0));
    assert_eq!(t.jc.as_deref(), Some("center"));
    assert_eq!(t.pct, Some(0.6));
    assert_eq!(t.width, None);
    assert!(t.fixed_layout);
    assert_eq!(
        (t.cell_pad_l, t.cell_pad_r, t.cell_pad_tb),
        (10.0, 5.0, 3.0)
    );
    assert_eq!((t.border.outer, t.border.inner), (2.0, 1.0));
    assert!(t.border.inner_h_explicit);
}

#[test]
fn default_and_named_table_style_supply_geometry() {
    let d = doc(&(table("", "") + &table(r#"<w:tblStyle w:val="Base"/>"#, "")));
    for t in d.tables() {
        inherited_base(t);
    }
    assert_eq!(d.tables().count(), 2);
}

#[test]
fn based_on_chain_overlays_only_declared_members() {
    let d = doc(&table(r#"<w:tblStyle w:val="Grand"/>"#, ""));
    let t = d.tables().next().unwrap();
    assert_eq!(t.indent, Some(15.0));
    assert_eq!(t.jc.as_deref(), Some("center"));
    assert!(t.fixed_layout);
    assert_eq!(t.pct, Some(0.6));
    assert_eq!(
        (t.cell_pad_l, t.cell_pad_r, t.cell_pad_tb),
        (15.0, 8.0, 3.0)
    );
    assert_eq!((t.border.outer, t.border.inner), (0.0, 0.0));
    assert_eq!(t.border_edges, Some([0.0; 6]));
    assert!(t.border.inner_h_explicit);
}

#[test]
fn direct_zero_auto_and_nil_override_inherited_values() {
    let d = doc(&table(
        r#"<w:tblStyle w:val="Grand"/><w:tblW w:type="auto" w:w="0"/>
    <w:tblInd w:w="0"/><w:jc w:val="left"/><w:tblLayout w:type="autofit"/>
    <w:tblCellMar><w:start w:w="0"/></w:tblCellMar>
    <w:tblBorders><w:top w:val="nil"/><w:left w:val="nil"/><w:bottom w:val="nil"/><w:right w:val="nil"/>
    <w:insideH w:val="nil"/><w:insideV w:val="nil"/></w:tblBorders>"#,
        "",
    ));
    let t = d.tables().next().unwrap();
    assert_eq!(t.indent, Some(0.0));
    assert_eq!(t.jc.as_deref(), Some("left"));
    assert_eq!((t.width, t.pct), (None, None));
    assert!(!t.fixed_layout);
    assert_eq!((t.cell_pad_l, t.cell_pad_r, t.cell_pad_tb), (0.0, 8.0, 3.0));
    assert_eq!((t.border.outer, t.border.inner), (0.0, 0.0));
}

#[test]
fn conditional_geometry_does_not_leak_and_cell_override_remains_local() {
    let body = table(r#"<w:tblStyle w:val="Base"/>"#, "").replace(
        "<w:tc><w:p>",
        r#"<w:tc><w:tcPr><w:tcMar><w:left w:w="40"/></w:tcMar></w:tcPr><w:p>"#,
    );
    let d = doc(&body);
    let t = d.tables().next().unwrap();
    inherited_base(t);
    assert_eq!(t.row_items[0].cells[0].pad_l, Some(2.0));
    assert_eq!(t.row_items[0].cells[0].shade, Some(0xFF0000));
    let d = doc(&table(r#"<w:tblStyle w:val="Unrelated"/>"#, ""));
    let t = d.tables().next().unwrap();
    assert_eq!(t.indent, None);
    assert_eq!(t.cell_pad_l, 0.0);
}

#[test]
fn nested_styles_resolve_independently() {
    let inner = table(
        r#"<w:tblStyle w:val="Grand"/><w:tblW w:type="dxa" w:w="1000"/>"#,
        "",
    );
    let d = doc(&table("", &inner));
    let outer = d.tables().next().unwrap();
    inherited_base(outer);
    let nested = &outer.row_items[0].cells[0].nested_tables[0].table;
    assert_eq!(nested.indent, Some(15.0));
    assert_eq!(nested.cell_pad_l, 15.0);
    assert_eq!((nested.width, nested.pct), (Some(50.0), None));
}

#[test]
fn top_bottom_margins_cascade_independently_and_cell_can_override_one_side() {
    let styles = r#"<w:styles xmlns:w="urn:w"><w:style w:type="table" w:styleId="Base" w:default="1">
    <w:tblPr><w:tblCellMar><w:top w:w="120"/><w:bottom w:w="240"/></w:tblCellMar></w:tblPr></w:style>
    <w:style w:type="table" w:styleId="Child"><w:basedOn w:val="Base"/><w:tblPr><w:tblCellMar><w:top w:w="0"/></w:tblCellMar></w:tblPr></w:style></w:styles>"#;
    let theme = Theme::default();
    let styles = parse_styles(styles, &theme);
    let body = table(r#"<w:tblStyle w:val="Child"/>"#, "").replace(
        "<w:tc><w:p>",
        r#"<w:tc><w:tcPr><w:tcMar><w:bottom w:w="80"/></w:tcMar></w:tcPr><w:p>"#,
    );
    let d = parse_document(
        &format!(r#"<w:document xmlns:w="urn:w"><w:body>{body}</w:body></w:document>"#),
        &styles,
        &theme,
        &HashMap::new(),
    );
    let t = d.tables().next().unwrap();
    assert_eq!((t.cell_pad_top, t.cell_pad_bottom), (Some(0.0), Some(12.0)));
    let c = &t.row_items[0].cells[0];
    assert_eq!((c.pad_top, c.pad_bottom), (None, Some(4.0)));
}

#[test]
fn swapping_vertical_margins_moves_text_but_not_row_bottom() {
    let Some(path) = common::font_path() else {
        return;
    };
    let fonts = ream_core::font::FontSet::new(&path).expect("font");
    let run = |top: u32, bottom: u32| {
        let body = format!(
            r#"<w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="320" w:lineRule="exact"/></w:pPr><w:r><w:t>Start</w:t></w:r></w:p>
        {}<w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="320" w:lineRule="exact"/></w:pPr><w:r><w:t>After</w:t></w:r></w:p>"#,
            table(
                &format!(
                    r#"<w:tblCellMar><w:top w:w="{top}"/><w:bottom w:w="{bottom}"/></w:tblCellMar>"#
                ),
                ""
            )
        );
        let theme = Theme::default();
        let d = parse_document(
            &format!(r#"<w:document xmlns:w="urn:w"><w:body>{body}</w:body></w:document>"#),
            &parse_styles("<w:styles/>", &theme),
            &theme,
            &HashMap::new(),
        );
        let (l, _) = ream_core::layout::layout(&d, &fonts, &HashMap::new(), 12.0, &HashMap::new());
        let y = |text: &str| {
            l.pages[0]
                .lines
                .iter()
                .find(|l| l.glyphs.iter().map(|g| g.ch).collect::<String>() == text)
                .unwrap()
                .baseline
        };
        (y("A"), y("After"))
    };
    let a = run(240, 40);
    let b = run(40, 240);
    assert!((b.0 - a.0 - 10.0).abs() < 0.05, "{a:?} {b:?}");
    assert!((b.1 - a.1).abs() < 0.05, "{a:?} {b:?}");
}

fn custom_doc(style: &str, body: &str) -> Doc {
    let theme = Theme::default();
    let styles = parse_styles(
        &format!(r#"<w:styles xmlns:w="urn:w">{style}</w:styles>"#),
        &theme,
    );
    parse_document(
        &format!(r#"<w:document xmlns:w="urn:w"><w:body>{body}</w:body></w:document>"#),
        &styles,
        &theme,
        &HashMap::new(),
    )
}
fn cell_text(t: &str, pr: &str, span: usize) -> String {
    format!(
        r#"<w:tc><w:tcPr><w:gridSpan w:val="{span}"/>{pr}</w:tcPr><w:p><w:pPr><w:spacing w:before="0" w:after="0" w:line="320" w:lineRule="exact"/></w:pPr><w:r><w:t>{t}</w:t></w:r></w:p></w:tc>"#
    )
}
fn rows(n: usize, m: usize) -> String {
    (0..n)
        .map(|i| {
            let cells = (0..m)
                .map(|j| cell_text(&format!("C{i}{j}"), "", 1))
                .collect::<String>();
            format!("<w:tr>{cells}</w:tr>")
        })
        .collect()
}
fn grid_table(id: &str, look: &str, cols: usize, rows: &str, extra: &str) -> String {
    format!(
        r#"<w:tbl><w:tblPr><w:tblStyle w:val="{id}"/><w:tblW w:w="{}" w:type="dxa"/><w:tblLayout w:type="fixed"/><w:tblLook w:val="{look}"/>{extra}</w:tblPr><w:tblGrid>{}</w:tblGrid>{rows}</w:tbl>"#,
        cols * 2000,
        r#"<w:gridCol w:w="2000"/>"#.repeat(cols)
    )
}

#[test]
fn style_cell_properties_and_direct_zero_overrides() {
    use ream_core::model::VAlign;
    let style = r#"<w:style w:type="table" w:styleId="Base">
        <w:tblPr><w:tblCellMar><w:left w:w="40"/><w:top w:w="20"/></w:tblCellMar></w:tblPr>
        <w:tcPr><w:tcMar><w:left w:w="120"/><w:top w:w="60"/><w:bottom w:w="40"/></w:tcMar>
        <w:tcBorders><w:bottom w:val="single" w:sz="16" w:color="FF0000"/></w:tcBorders><w:vAlign w:val="center"/></w:tcPr></w:style>"#;
    let r = format!(
        "<w:tr>{}{}</w:tr>",
        cell_text("A", "", 1),
        cell_text(
            "B",
            r#"<w:tcMar><w:left w:w="0"/><w:top w:w="0"/></w:tcMar><w:vAlign w:val="top"/>"#,
            1
        )
    );
    let d = custom_doc(
        style,
        &grid_table(
            "Base",
            "0600",
            2,
            &r,
            r#"<w:tblCellMar><w:left w:w="20"/><w:top w:w="0"/></w:tblCellMar>"#,
        ),
    );
    let t = d.tables().next().unwrap();
    let a = &t.row_items[0].cells[0];
    let b = &t.row_items[0].cells[1];
    assert_eq!(
        (a.pad_l, a.pad_top, a.pad_bottom, a.valign),
        (Some(6.), Some(3.), Some(2.), VAlign::Center)
    );
    assert_eq!(
        (b.pad_l, b.pad_top, b.pad_bottom, b.valign),
        (Some(0.), Some(0.), Some(2.), VAlign::Top)
    );
    assert!(b.valign_explicit);
    // Word ignores unconditional style tcBorders.
    assert_eq!(a.borders, [None; 4]);
}

#[test]
fn conditional_cell_group_inheritance_is_replaced_only_when_nonempty() {
    let style = r#"<w:style w:type="table" w:styleId="Parent">
        <w:tcPr><w:tcMar><w:top w:w="60"/></w:tcMar></w:tcPr>
        <w:tblStylePr w:type="firstRow"><w:tcPr><w:tcMar><w:top w:w="120"/></w:tcMar><w:tcBorders><w:bottom w:val="single" w:sz="16" w:color="C00000"/></w:tcBorders></w:tcPr></w:tblStylePr></w:style>
        <w:style w:type="table" w:styleId="Child"><w:basedOn w:val="Parent"/><w:tblStylePr w:type="firstRow"><w:tcPr><w:tcMar><w:bottom w:w="80"/></w:tcMar></w:tcPr></w:tblStylePr></w:style>
        <w:style w:type="table" w:styleId="Empty"><w:basedOn w:val="Parent"/><w:tblStylePr w:type="firstRow"><w:tcPr/></w:tblStylePr></w:style>
        <w:style w:type="table" w:styleId="Run"><w:basedOn w:val="Parent"/><w:tblStylePr w:type="firstRow"><w:rPr><w:b/></w:rPr></w:tblStylePr></w:style>"#;
    for id in ["Child", "Empty", "Run"] {
        let d = custom_doc(style, &grid_table(id, "0620", 2, &rows(2, 2), ""));
        let t = d.tables().next().unwrap();
        let c = &t.row_items[0].cells[1];
        if id == "Child" {
            assert_eq!(
                (c.pad_top, c.pad_bottom, c.borders[2]),
                (Some(3.), Some(4.), None)
            );
        } else {
            assert_eq!((c.pad_top, c.borders[2]), (Some(6.), Some(2.)));
        }
    }
}

#[test]
fn conditional_row_wide_margins_and_band_size_defaults() {
    let style = r#"<w:style w:type="table" w:styleId="Band"><w:tblPr><w:tblStyleRowBandSize w:val="2"/><w:tblStyleColBandSize w:val="2"/></w:tblPr>
      <w:tblStylePr w:type="firstRow"><w:tcPr><w:tcMar><w:top w:w="120"/></w:tcMar></w:tcPr></w:tblStylePr>
      <w:tblStylePr w:type="band1Horz"><w:tcPr><w:tcMar><w:top w:w="80"/></w:tcMar><w:tcBorders><w:bottom w:val="single" w:sz="8" w:color="C00000"/></w:tcBorders></w:tcPr></w:tblStylePr>
      <w:tblStylePr w:type="band2Horz"><w:tcPr><w:tcMar><w:top w:w="20"/></w:tcMar><w:tcBorders><w:bottom w:val="single" w:sz="8" w:color="0000CC"/></w:tcBorders></w:tcPr></w:tblStylePr>
      <w:tblStylePr w:type="band1Vert"><w:tcPr><w:tcMar><w:left w:w="160"/></w:tcMar></w:tcPr></w:tblStylePr>
      <w:tblStylePr w:type="band2Vert"><w:tcPr><w:tcMar><w:left w:w="40"/></w:tcMar></w:tcPr></w:tblStylePr>
      <w:tblStylePr w:type="wholeTable"><w:tcPr><w:tcMar><w:right w:w="400"/></w:tcMar></w:tcPr></w:tblStylePr>
      </w:style>"#;
    let d = custom_doc(style, &grid_table("Band", "0020", 5, &rows(6, 5), ""));
    let t = d.tables().next().unwrap();
    for (i, row) in t.row_items.iter().enumerate() {
        for c in &row.cells {
            assert_eq!(
                c.pad_l,
                Some(8.),
                "last incomplete vertical band still sets row-wide margins"
            );
            assert_eq!(c.pad_top, Some([6., 4., 4., 1., 1., 4.][i]));
            assert_eq!(c.pad_r, None, "wholeTable conditional discarded by Word");
            let expected = if i == 2 || i == 4 { Some(1.) } else { None };
            assert_eq!(
                c.borders[2], expected,
                "only completed band edges get a bottom border"
            );
        }
    }
    let omitted = style.replace(
        r#"<w:tblStyleRowBandSize w:val="2"/><w:tblStyleColBandSize w:val="2"/>"#,
        "",
    );
    let d = custom_doc(&omitted, &grid_table("Band", "0000", 5, &rows(3, 5), ""));
    for row in &d.tables().next().unwrap().row_items {
        for c in &row.cells {
            assert_eq!((c.pad_top, c.pad_l, c.borders[2]), (None, None, None));
        }
    }
}

#[test]
fn conditional_inside_horizontal_uses_legacy_preceding_row_declaration() {
    let style = r#"<w:style w:type="table" w:styleId="S"><w:tblStylePr w:type="firstCol"><w:tcPr>
      <w:tcBorders><w:insideH w:val="single" w:sz="16" w:color="008800"/><w:right w:val="single" w:sz="8" w:color="C00000"/></w:tcBorders>
      </w:tcPr></w:tblStylePr></w:style>"#;
    let r = format!(
        "<w:tr>{}{}</w:tr><w:tr>{}{}</w:tr>",
        cell_text("A", "", 1),
        cell_text("B", "", 1),
        cell_text("C", "", 2),
        cell_text("D", "", 1)
    );
    let d = custom_doc(style, &grid_table("S", "0680", 3, &r, ""));
    let cells = &d.tables().next().unwrap().row_items;
    assert_eq!(cells[0].cells[0].borders[2], Some(2.));
    assert_eq!(cells[1].cells[0].borders[0], Some(2.));
    assert_eq!(cells[1].cells[0].legacy_top_border, Some(None));
    assert_eq!(cells[1].cells[0].borders[3], Some(1.));
}

#[test]
fn exact_row_vertical_margins_use_row_maximum_and_bottom_extent() {
    use ream_core::model::VAlign;
    let Some(path) = common::font_path() else {
        return;
    };
    let fonts = ream_core::font::FontSet::new(&path).unwrap();
    let r = |i, values: &[(u32, u32)]| {
        let cells=values.iter().enumerate().map(|(j,(t,b))|cell_text(&format!("C{i}{j}"),&format!(r#"<w:tcMar><w:top w:w="{t}"/><w:bottom w:w="{b}"/></w:tcMar><w:vAlign w:val="top"/>"#),1)).collect::<String>();
        format!(r#"<w:tr><w:trPr><w:trHeight w:val="800" w:hRule="exact"/></w:trPr>{cells}</w:tr>"#)
    };
    let r = r(0, &[(0, 40), (60, 40), (160, 40)]) + &r(1, &[(60, 0), (60, 40), (60, 160)]);
    let d = custom_doc("", &grid_table("S", "0600", 3, &r, ""));
    assert_eq!(
        d.tables().next().unwrap().row_items[0].cells[0].valign,
        VAlign::Top
    );
    let (l, _) = ream_core::layout::layout(&d, &fonts, &HashMap::new(), 12., &HashMap::new());
    let at = |t: &str| {
        l.pages[0]
            .lines
            .iter()
            .find(|l| l.glyphs.iter().map(|g| g.ch).collect::<String>() == t)
            .unwrap()
            .baseline
    };
    assert!((at("C00") - at("C01")).abs() < 0.01 && (at("C01") - at("C02")).abs() < 0.01);
    assert!((at("C10") - at("C12")).abs() < 0.01);
    assert!((at("C00") - at("C10") - 37.).abs() < 0.01);
}

#[test]
fn compatibility_mode_selects_base_anchor_and_conditional_vertical_alignment() {
    let Some(path) = common::font_path() else {
        return;
    };
    let fonts = ream_core::font::FontSet::new(&path).unwrap();
    let style = r#"<w:style w:type="table" w:styleId="S"><w:tblPr><w:tblInd w:w="0" w:type="dxa"/></w:tblPr>
       <w:tcPr><w:tcMar><w:left w:w="120"/><w:top w:w="60"/><w:bottom w:w="40"/></w:tcMar><w:vAlign w:val="center"/></w:tcPr>
       <w:tblStylePr w:type="firstRow"><w:tcPr><w:tcMar><w:left w:w="160"/></w:tcMar><w:vAlign w:val="top"/></w:tcPr></w:tblStylePr></w:style>"#;
    let r = format!(
        r#"<w:tr><w:trPr><w:trHeight w:val="800" w:hRule="exact"/></w:trPr>{}</w:tr>"#,
        cell_text("A", "", 1)
    );
    let body = grid_table("S", "0620", 1, &r, "");
    let run = |mode| {
        let mut d = custom_doc(style, &body);
        d.compat_mode = mode;
        let (l, _) = ream_core::layout::layout(&d, &fonts, &HashMap::new(), 12., &HashMap::new());
        let ln = l.pages[0]
            .lines
            .iter()
            .find(|l| l.glyphs.iter().map(|g| g.ch).collect::<String>() == "A")
            .unwrap();
        (ln.glyphs[0].x, ln.baseline)
    };
    let a = run(14);
    let b = run(15);
    assert!(
        (a.0 - 2.).abs() < 0.01 && (b.0 - 8.).abs() < 0.01,
        "{a:?} {b:?}"
    );
    assert!((a.1 - b.1 - 10.5).abs() < 0.01, "{a:?} {b:?}");
}

#[test]
fn row_table_exceptions_are_local_and_cell_styles_take_precedence() {
    let style = r#"<w:style w:type="table" w:styleId="S"><w:tcPr><w:tcMar><w:left w:w="120"/><w:top w:w="60"/></w:tcMar></w:tcPr><w:tblStylePr w:type="firstRow"><w:tcPr><w:tcMar><w:left w:w="200"/><w:top w:w="100"/></w:tcMar></w:tcPr></w:tblStylePr></w:style>"#;
    let ex = r#"<w:tblPrEx><w:tblCellMar><w:left w:w="80"/><w:top w:w="20"/><w:right w:w="140"/><w:bottom w:w="0"/></w:tblCellMar></w:tblPrEx>"#;
    let r = format!(
        "<w:tr>{ex}{}{}</w:tr><w:tr>{}{}</w:tr>",
        cell_text("A", "", 1),
        cell_text(
            "B",
            r#"<w:tcMar><w:left w:w="0"/><w:bottom w:w="80"/></w:tcMar>"#,
            1
        ),
        cell_text("C", "", 1),
        cell_text("D", "", 1)
    );
    let d = custom_doc(
        style,
        &grid_table(
            "S",
            "0620",
            2,
            &r,
            r#"<w:tblCellMar><w:right w:w="40"/><w:bottom w:w="40"/></w:tblCellMar>"#,
        ),
    );
    let t = d.tables().next().unwrap();
    assert_eq!((t.cell_pad_r, t.cell_pad_bottom), (2., Some(2.)));
    assert_eq!(
        t.row_items[0].exception_margins,
        [Some(1.), Some(4.), Some(0.), Some(7.)]
    );
    let a = &t.row_items[0].cells[0];
    let b = &t.row_items[0].cells[1];
    let c = &t.row_items[1].cells[0];
    assert_eq!(
        (a.pad_l, a.pad_top, a.pad_r, a.pad_bottom),
        (Some(10.), Some(5.), Some(7.), Some(0.))
    );
    assert_eq!(
        (b.pad_l, b.pad_top, b.pad_bottom),
        (Some(0.), Some(5.), Some(4.))
    );
    assert_eq!(
        (c.pad_l, c.pad_top, c.pad_r, c.pad_bottom),
        (Some(6.), Some(3.), None, None)
    );
    assert_eq!(t.row_items[1].exception_margins, [None; 4]);
}

#[test]
fn row_exception_scope_does_not_leak_into_nested_or_following_tables() {
    let inner = grid_table(
        "Missing",
        "0600",
        1,
        &rows(1, 1),
        r#"<w:tblCellMar><w:left w:w="60"/></w:tblCellMar>"#,
    );
    let a = cell_text("Outer", "", 1).replace("</w:tc>", &format!("{inner}</w:tc>"));
    let ex = r#"<w:tblPrEx><w:tblCellMar><w:left w:w="160"/></w:tblCellMar><w:tblBorders><w:left w:val="single" w:sz="24" w:color="C00000"/></w:tblBorders></w:tblPrEx>"#;
    let r = format!(
        "<w:tr>{ex}{a}</w:tr><w:tr>{}</w:tr>",
        cell_text("After", "", 1)
    );
    let body = grid_table(
        "Missing",
        "0600",
        1,
        &r,
        r#"<w:tblCellMar><w:left w:w="40"/></w:tblCellMar>"#,
    ) + &grid_table("Missing", "0600", 1, &rows(1, 1), "");
    let d = custom_doc("", &body);
    let ts: Vec<_> = d.tables().collect();
    assert_eq!(ts.len(), 2);
    let a = &ts[0].row_items[0].cells[0];
    assert_eq!((ts[0].cell_pad_l, a.pad_l), (2., Some(8.)));
    assert_eq!(
        ts[0].row_items[0].exception_borders[1].unwrap().color,
        0xC00000
    );
    assert_eq!(ts[0].row_items[1].cells[0].pad_l, None);
    assert_eq!(ts[0].row_items[1].exception_borders, [None; 6]);
    let nested = &a.nested_tables[0].table;
    assert_eq!(nested.cell_pad_l, 3.);
    assert_eq!(nested.row_items[0].exception_margins, [None; 4]);
    assert_eq!(ts[1].row_items[0].exception_borders, [None; 6]);
}

#[test]
fn row_exception_borders_supply_raw_row_edges_not_whole_table() {
    let Some(path) = common::font_path() else {
        return;
    };
    let fonts = ream_core::font::FontSet::new(&path).unwrap();
    let grid = r#"<w:tblBorders><w:top w:val="single" w:sz="8"/><w:left w:val="single" w:sz="8"/><w:bottom w:val="single" w:sz="8"/><w:right w:val="single" w:sz="8"/><w:insideH w:val="single" w:sz="8"/><w:insideV w:val="single" w:sz="8"/></w:tblBorders>"#;
    let ex = r#"<w:tblPrEx><w:tblBorders><w:top w:val="single" w:sz="16" w:color="C00000"/><w:bottom w:val="double" w:sz="8" w:color="AA0088"/><w:insideV w:val="single" w:sz="24" w:color="008800"/></w:tblBorders></w:tblPrEx>"#;
    let r = format!(
        "{}<w:tr>{ex}{}{}</w:tr><w:tr>{}{}</w:tr>",
        rows(1, 2),
        cell_text("M0", "", 1),
        cell_text("M1", "", 1),
        cell_text("Z0", "", 1),
        cell_text("Z1", "", 1)
    );
    let d = custom_doc("", &grid_table("Missing", "0600", 2, &r, grid));
    let t = d.tables().next().unwrap();
    assert_eq!(t.border_edges, Some([1.; 6]));
    assert_eq!(t.row_items[0].exception_borders, [None; 6]);
    assert_eq!(
        t.row_items[1].exception_borders[5]
            .unwrap()
            .effective_width(),
        3.
    );
    assert_eq!(t.row_items[2].exception_borders, [None; 6]);
    let (l, _) = ream_core::layout::layout(&d, &fonts, &HashMap::new(), 12., &HashMap::new());
    let colored: Vec<_> = l.pages[0]
        .rects
        .iter()
        .filter_map(|r| r.border_paint.map(|(s, _)| (s.color, r.w, r.h)))
        .filter(|(c, _, _)| *c != 0)
        .collect();
    assert_eq!(colored.len(), 1, "{colored:?}");
    assert_eq!(colored[0].0, 0x008800);
    assert!(colored[0].1.abs() < 0.01 && colored[0].2 > 10.);
}
