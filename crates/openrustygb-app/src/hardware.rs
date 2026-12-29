//! Offline lookups never enumerate hardware or call a controller.
use openrustygb_domain::hardware::{Registration, hid_candidates, pci_candidates, search};
use std::error::Error;
use std::io::{self, Write};

pub(super) const USAGE: &str = "  openrustygb list-hardware [search terms]\n  openrustygb match-hid VID PID INTERFACE PAGE USAGE\n  openrustygb match-pci VID PID SUBVENDOR SUBDEVICE\n    Offline catalog. Hexadecimal IDs, page and usage. Decimal interface.";

pub(super) fn dispatch(args: &[String]) -> Option<Result<(), Box<dyn Error>>> {
    let (cmd, tail) = args.split_first()?;
    if !matches!(cmd.as_str(), "list-hardware" | "match-hid" | "match-pci") {
        return None;
    }
    Some(lookup(cmd, tail))
}

pub(super) fn id(text: &str) -> Result<u16, std::num::ParseIntError> {
    u16::from_str_radix(
        text.strip_prefix("0x")
            .or_else(|| text.strip_prefix("0X"))
            .unwrap_or(text),
        16,
    )
}

fn lookup(cmd: &str, args: &[String]) -> Result<(), Box<dyn Error>> {
    match (cmd, args) {
        ("list-hardware", words) => print_rows(search(&words.join(" ")))?,
        ("match-hid", [vid, pid, iface, page, usage]) => print_rows(hid_candidates(
            id(vid)?,
            id(pid)?,
            iface.parse()?,
            id(page)?,
            id(usage)?,
        ))?,
        ("match-pci", [vid, pid, vendor, device]) => {
            print_rows(pci_candidates(id(vid)?, id(pid)?, id(vendor)?, id(device)?))?;
        }
        _ => return Err(USAGE.into()),
    }
    Ok(())
}

fn print_rows(rows: impl Iterator<Item = &'static Registration>) -> io::Result<()> {
    let mut out = io::BufWriter::new(io::stdout().lock());
    writeln!(
        out,
        "Offline catalog entries. Device operation is unverified."
    )?;
    writeln!(
        out,
        "Name\tTransport\tIdentifiers\tSelectors\tRust driver\tSource condition\tKnown restriction"
    )?;
    let mut count = 0;
    for row in rows {
        writeln!(
            out,
            "{}\t{}\t{}\t{}\t{}\t{}\t{}",
            row.name,
            row.transport,
            row.ids,
            row.selectors,
            row.driver,
            row.condition,
            row.restriction()
        )?;
        count += 1;
    }
    writeln!(out, "{count} matching registrations")?;
    out.flush()
}
