use super::*;

pub(crate) fn remove(directory: &Path, dry_run: bool) -> io::Result<&'static str> {
    if journal::load(directory)?.is_none() {
        return Ok("No gateway installation is recorded.");
    }
    let _lock = if dry_run {
        None
    } else {
        Some(lock(directory)?)
    };
    let Some(intent) = journal::load(directory)? else {
        return Ok("No gateway installation is recorded.");
    };
    if std::fs::exists(directory.join(CAPTURE_FILE))? {
        return Err(io::Error::other(
            "disconnect or recover the managed gateway session before removing installation",
        ));
    }
    verify_forwarding_disabled(&intent.lan_interface)?;
    if dry_run {
        firewall::inspect_removable_guard(&intent)?;
        return Ok("Would remove the verified closed gateway guard and its installation intent.");
    }
    firewall::remove_closed(&intent)?;
    journal::clear(directory)?;
    Ok("Gateway installation removed.")
}
