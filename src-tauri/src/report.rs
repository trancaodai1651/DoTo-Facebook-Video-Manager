use crate::*;
use std::{
    fs::File,
    io::{BufWriter, Seek, Write},
    path::Path,
};
use zip::{write::SimpleFileOptions, ZipWriter};
fn escape(v: &str) -> String {
    v.chars()
        .filter(|c| *c >= ' ' || matches!(c, '\n' | '\r' | '\t'))
        .take(32000)
        .collect::<String>()
        .replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}
pub fn csv(v: &str) -> String {
    let protect = v
        .trim_start_matches(|c: char| c.is_whitespace() || c.is_control() || c == '\u{feff}')
        .starts_with(['=', '+', '-', '@', '＝', '＋', '－', '＠'])
        || v.starts_with(['\t', '\r', '\n']);
    format!(
        "\"{}{}\"",
        if protect { "'" } else { "" },
        v.replace('"', "\"\"")
    )
}
fn sheet<W: Write + Seek>(out: W) -> Result<ZipWriter<W>> {
    let mut z = ZipWriter::new(out);
    let opt = SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
    for (file, data) in [
        (
            "[Content_Types].xml",
            r#"<Types xmlns="http://schemas.openxmlformats.org/package/2006/content-types"><Default Extension="rels" ContentType="application/vnd.openxmlformats-package.relationships+xml"/><Default Extension="xml" ContentType="application/xml"/><Override PartName="/xl/workbook.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.sheet.main+xml"/><Override PartName="/xl/worksheets/sheet1.xml" ContentType="application/vnd.openxmlformats-officedocument.spreadsheetml.worksheet+xml"/></Types>"#,
        ),
        (
            "_rels/.rels",
            r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument" Target="xl/workbook.xml"/></Relationships>"#,
        ),
        (
            "xl/workbook.xml",
            r#"<workbook xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main" xmlns:r="http://schemas.openxmlformats.org/officeDocument/2006/relationships"><sheets><sheet name="DoTo" sheetId="1" r:id="rId1"/></sheets></workbook>"#,
        ),
        (
            "xl/_rels/workbook.xml.rels",
            r#"<Relationships xmlns="http://schemas.openxmlformats.org/package/2006/relationships"><Relationship Id="rId1" Type="http://schemas.openxmlformats.org/officeDocument/2006/relationships/worksheet" Target="worksheets/sheet1.xml"/></Relationships>"#,
        ),
    ] {
        z.start_file(file, opt)?;
        z.write_all(data.as_bytes())?;
    }
    z.start_file("xl/worksheets/sheet1.xml", opt)?;
    z.write_all(br#"<worksheet xmlns="http://schemas.openxmlformats.org/spreadsheetml/2006/main"><sheetViews><sheetView workbookViewId="0"><pane ySplit="1" topLeftCell="A2" state="frozen"/></sheetView></sheetViews><cols><col min="1" max="40" width="22" customWidth="1"/></cols><sheetData>"#)?;
    Ok(z)
}
fn line(w: &mut impl Write, row: &[String], xlsx: bool) -> Result<()> {
    if xlsx {
        write!(w, "<row>")?;
        for cell in row {
            write!(
                w,
                r#"<c t="inlineStr"><is><t xml:space="preserve">{}</t></is></c>"#,
                escape(cell)
            )?
        }
        write!(w, "</row>")?
    } else {
        write!(
            w,
            "{}\r\n",
            row.iter().map(|v| csv(v)).collect::<Vec<_>>().join(",")
        )?
    }
    Ok(())
}
pub const HISTORY:&str="SELECT id,name,page_id,start,end,created,finished,found,eligible,found-eligible unsupported,duplicates,outside,estimated,status,calls,pages_read,error FROM scans ORDER BY id DESC";
pub const JOBS:&str="SELECT j.id,j.page_id,j.page_name,j.scan,j.confirmed,j.finished,j.operation,j.filters,j.partial,j.total,count(q.id) queues,sum(q.success) success,sum(q.failed) failed,sum(q.skipped) skipped,sum(q.review) review,sum(q.pending) pending FROM deletion_jobs j JOIN queues q ON j.id=q.job WHERE j.confirmed IS NOT NULL GROUP BY j.id ORDER BY j.id DESC";
pub const ITEMS:&str="SELECT q.job,q.name,q.page_id,q.position,q.scan,i.post,t.title,t.kind,t.video,t.live,t.reel,i.status,i.updated,i.error,i.attempts FROM deletion_items i JOIN queues q ON q.id=i.queue JOIN deletion_jobs j ON j.id=q.job JOIN deletion_snapshots t ON t.scan=q.scan AND t.post=i.post AND t.outside=j.outside WHERE q.confirmed IS NOT NULL ORDER BY q.job DESC,q.position,i.rowid";
pub fn export(db: &Connection, dir: &Path, arg: &Value) -> Result<Value> {
    let format = s(arg, "format");
    let kind = s(arg, "report");
    ensure!(matches!(format, "csv" | "xlsx" | "json"), "Sai định dạng");
    let f: plan::Filter = serde_json::from_value(arg.clone())?;
    let query=match kind{
 "usage"=>"SELECT created,app_ref,page,account,token_kind,version,endpoint,category,method,job,queue,elapsed_ms,status,code,subcode,retry,success,throttle,subrequests,peak,calls,cpu,wall,retry_after,error FROM api_request_metrics ORDER BY id DESC".into(),
 "events"=>"SELECT * FROM api_rate_limit_events ORDER BY id DESC".into(),
 "scans"=>HISTORY.to_string(),"jobs"=>JOBS.to_string(),"items"=>ITEMS.to_string(),
 "videos"=>format!("SELECT scan,post,video,reel,live,title,description,kind,published,duration,views,reason,({}) eligible {}",plan::available(),f.clause()),_=>bail!("Sai loại báo cáo")
 };
    let mut stmt = db.prepare(&query)?;
    let names: Vec<String> = stmt.column_names().iter().map(|s| s.to_string()).collect();
    let mut rs = if kind == "videos" {
        stmt.query(f.args())?
    } else {
        stmt.query([])?
    };
    std::fs::create_dir_all(dir)?;
    let path = dir.join(format!(
        "DoTo-{kind}-{}-{}.{}",
        now(),
        &uuid::Uuid::new_v4().to_string()[..6],
        format
    ));
    let mut out = BufWriter::new(File::create_new(&path)?);
    let mut z = if format == "xlsx" {
        Some(sheet(BufWriter::new(
            File::options().write(true).open(&path)?,
        ))?)
    } else {
        None
    };
    if let Some(zip) = z.as_mut() {
        line(zip, &names, true)?
    } else if format == "csv" {
        out.write_all(&[239, 187, 191])?;
        line(&mut out, &names, false)?
    } else {
        write!(out, "[")?
    }
    let mut count = 0;
    while let Some(r) = rs.next()? {
        let mut row = vec![];
        for i in 0..names.len() {
            use rusqlite::types::ValueRef::*;
            row.push(match r.get_ref(i)? {
                Integer(n) => n.to_string(),
                Real(n) => n.to_string(),
                Text(v) => String::from_utf8_lossy(v).into_owned(),
                _ => String::new(),
            })
        }
        if let Some(zip) = z.as_mut() {
            ensure!(count < 1048575, "Vượt số dòng Excel. Hãy dùng CSV");
            line(zip, &row, true)?
        } else if format == "csv" {
            line(&mut out, &row, false)?
        } else {
            if count > 0 {
                write!(out, ",")?
            }
            serde_json::to_writer(
                &mut out,
                &names
                    .iter()
                    .zip(row)
                    .collect::<std::collections::BTreeMap<_, _>>(),
            )?;
        }
        count += 1;
    }
    if let Some(mut zip) = z {
        write!(zip, "</sheetData></worksheet>")?;
        zip.finish()?.flush()?
    } else if format == "json" {
        write!(out, "]")?
    }
    out.flush()?;
    Ok(json!({"count":count,"path":path}))
}
