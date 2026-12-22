//! 평문 변환의 문단·표 배치. 글자는 한 번만 내보내고 표는 줄과 칸이 보이는 Markdown 표로 만든다.
use roxmltree::Node;
use std::collections::BTreeMap;

const EOL: &str = "\r\n";
const MAX_DEPTH: usize = 256;
const MAX_COLUMNS: usize = 1_000;

enum Block {
    Text(String),
    Table(Vec<Vec<Vec<Block>>>),
}

struct Reader<'a> {
    namespace: &'a str,
    docx: bool,
    decode: fn(&str) -> String,
}

/// 문서 순서의 문단과 표. 표 하나는 여러 줄을 담은 문자열 하나다.
pub(crate) fn read(
    root: Node<'_, '_>,
    namespace: &str,
    docx: bool,
    decode: fn(&str) -> String,
) -> Result<Vec<String>, String> {
    let reader = Reader {
        namespace,
        docx,
        decode,
    };
    let mut blocks = vec![];
    reader.children(root, &mut None, &mut blocks, 0)?;
    let mut output = vec![];
    write(blocks, &mut output);
    Ok(output)
}

/// 읽는 중인 문단. 각주·글상자처럼 문장 중간에 놓인 글은 문단이 끝난 뒤에 둔다.
#[derive(Default)]
struct Paragraph {
    text: String,
    after: Vec<Block>,
}

impl Reader<'_> {
    fn is(&self, node: Node<'_, '_>, name: &str) -> bool {
        node.has_tag_name((self.namespace, name))
    }

    fn flush(&self, paragraph: &mut Paragraph, output: &mut Vec<Block>) {
        let text = (self.decode)(&std::mem::take(&mut paragraph.text));
        if !text.trim_matches(crate::office_text::net_space).is_empty() {
            output.push(Block::Text(text));
        }
    }

    fn children(
        &self,
        node: Node<'_, '_>,
        paragraph: &mut Option<Paragraph>,
        output: &mut Vec<Block>,
        depth: usize,
    ) -> Result<(), String> {
        if depth > MAX_DEPTH {
            return Err("문서 구조의 중첩이 너무 깊습니다.".into());
        }
        for child in node.children().filter(|n| n.is_element()) {
            if self.is(child, "p") {
                let mut inner = Some(Paragraph::default());
                let mut blocks = vec![];
                self.children(child, &mut inner, &mut blocks, depth + 1)?;
                let mut inner = inner.unwrap_or_default();
                self.flush(&mut inner, &mut blocks);
                blocks.append(&mut inner.after);
                match paragraph {
                    Some(outer) => outer.after.append(&mut blocks),
                    None => output.append(&mut blocks),
                }
            } else if self.is(child, "tbl") {
                if let Some(outer) = paragraph {
                    self.flush(outer, output);
                }
                self.table(child, output, depth + 1)?;
            } else if self.is(child, "t") {
                if let Some(outer) = paragraph {
                    for text in child.descendants().filter(|n| n.is_text()) {
                        outer.text.push_str(text.text().unwrap_or(""));
                    }
                }
            } else {
                if self.docx
                    && let Some(outer) = paragraph
                {
                    if self.is(child, "tab") {
                        outer.text.push('\t');
                    } else if self.is(child, "br") || self.is(child, "cr") {
                        outer.text.push(' ');
                    }
                }
                self.children(child, paragraph, output, depth + 1)?;
            }
        }
        Ok(())
    }

    fn table(
        &self,
        table: Node<'_, '_>,
        output: &mut Vec<Block>,
        depth: usize,
    ) -> Result<(), String> {
        let mut rows = vec![];
        self.collect("tr", table, &mut rows, output, depth)?;
        let mut grid: BTreeMap<usize, BTreeMap<usize, Vec<Block>>> = BTreeMap::new();
        for (index, row) in rows.into_iter().enumerate() {
            let mut cells = vec![];
            self.collect("tc", row, &mut cells, output, depth)?;
            let mut next = if self.docx {
                self.docx_number(row, "trPr", "gridBefore", 0)
            } else {
                0
            };
            for cell in cells {
                let (line, column) = if self.docx {
                    let column = next;
                    next += self.docx_number(cell, "tcPr", "gridSpan", 1);
                    (index, column)
                } else {
                    let column = next;
                    next += 1;
                    self.address(cell).unwrap_or((index, column))
                };
                let mut content = vec![];
                self.children(cell, &mut None, &mut content, depth + 1)?;
                // 주소가 겹치는 손상된 표에서도 글자를 버리지 않는다.
                grid.entry(line)
                    .or_default()
                    .entry(column)
                    .or_default()
                    .append(&mut content);
            }
        }
        // 글이 없는 줄과 칸은 빼고, 남은 칸의 위치 관계는 유지한다.
        let mut columns: Vec<usize> = grid
            .values()
            .flat_map(|row| row.iter())
            .filter(|(_, blocks)| !blocks.is_empty())
            .map(|(column, _)| *column)
            .collect();
        columns.sort_unstable();
        columns.dedup();
        if columns.len() > MAX_COLUMNS {
            return Err("표의 칸이 너무 많습니다.".into());
        }
        let mut lines: Vec<Vec<Vec<Block>>> = grid
            .into_values()
            .map(|mut row| {
                columns
                    .iter()
                    .map(|column| row.remove(column).unwrap_or_default())
                    .collect::<Vec<_>>()
            })
            .filter(|row| row.iter().any(|cell| !cell.is_empty()))
            .collect();
        // 제목 상자나 테두리로 쓴 한 칸짜리 표는 일반 문단으로 푼다.
        if lines.len() == 1 && columns.len() == 1 {
            output.append(&mut lines[0][0]);
        } else if !lines.is_empty() {
            output.push(Block::Table(lines));
        }
        Ok(())
    }

    // 줄 또는 칸을 모은다. 표 제목처럼 그 밖에 있는 글은 표 앞에 둔다.
    fn collect<'a, 'b>(
        &self,
        name: &str,
        node: Node<'a, 'b>,
        found: &mut Vec<Node<'a, 'b>>,
        output: &mut Vec<Block>,
        depth: usize,
    ) -> Result<(), String> {
        if depth > MAX_DEPTH {
            return Err("문서 구조의 중첩이 너무 깊습니다.".into());
        }
        for child in node.children().filter(|n| n.is_element()) {
            if self.is(child, name) {
                found.push(child);
            } else if self.is(child, "p") || self.is(child, "tbl") {
                self.single(child, output, depth + 1)?;
            } else {
                self.collect(name, child, found, output, depth + 1)?;
            }
        }
        Ok(())
    }

    fn single(
        &self,
        node: Node<'_, '_>,
        output: &mut Vec<Block>,
        depth: usize,
    ) -> Result<(), String> {
        if self.is(node, "tbl") {
            return self.table(node, output, depth);
        }
        let mut paragraph = Some(Paragraph::default());
        self.children(node, &mut paragraph, output, depth)?;
        let mut paragraph = paragraph.unwrap_or_default();
        self.flush(&mut paragraph, output);
        output.append(&mut paragraph.after);
        Ok(())
    }

    fn address(&self, cell: Node<'_, '_>) -> Option<(usize, usize)> {
        let address = cell.children().find(|n| self.is(*n, "cellAddr"))?;
        let number = |name| address.attribute(name)?.trim().parse::<usize>().ok();
        Some((number("rowAddr")?, number("colAddr")?))
    }

    fn docx_number(&self, node: Node<'_, '_>, group: &str, name: &str, default: usize) -> usize {
        node.children()
            .find(|n| self.is(*n, group))
            .and_then(|n| n.children().find(|n| self.is(*n, name)))
            .and_then(|n| n.attribute((self.namespace, "val"))?.trim().parse().ok())
            .filter(|n| *n <= MAX_COLUMNS)
            .unwrap_or(default)
    }
}

fn write(blocks: Vec<Block>, output: &mut Vec<String>) {
    for block in blocks {
        match block {
            Block::Text(text) => output.push(text),
            Block::Table(rows) => {
                let mut inner = vec![];
                output.push(table_text(rows, &mut inner));
                // 안쪽 표는 바깥 표 바로 뒤에 두고 칸에는 번호만 남긴다.
                let mut index = 0;
                while index < inner.len() {
                    let rows = std::mem::take(&mut inner[index]);
                    index += 1;
                    let text = table_text(rows, &mut inner);
                    output.push(format!("[안쪽 표 {index}]"));
                    output.push(text);
                }
            }
        }
    }
}

type Rows = Vec<Vec<Vec<Block>>>;

fn table_text(rows: Rows, inner: &mut Vec<Rows>) -> String {
    let mut lines = vec![];
    for (index, row) in rows.into_iter().enumerate() {
        let width = row.len();
        let cells: Vec<String> = row.into_iter().map(|cell| cell_text(cell, inner)).collect();
        lines.push(format!("| {} |", cells.join(" | ")));
        if index == 0 {
            lines.push(format!("|{}", "---|".repeat(width)));
        }
    }
    lines.join(EOL)
}

fn cell_text(blocks: Vec<Block>, inner: &mut Vec<Rows>) -> String {
    blocks
        .into_iter()
        .map(|block| match block {
            Block::Text(text) => text
                .trim_matches(crate::office_text::net_space)
                .replace("\r\n", " ")
                .replace(['\r', '\n'], " ")
                .replace('|', "\\|"),
            Block::Table(rows) => {
                inner.push(rows);
                format!("[안쪽 표 {}]", inner.len())
            }
        })
        .collect::<Vec<_>>()
        .join("<br>")
}
