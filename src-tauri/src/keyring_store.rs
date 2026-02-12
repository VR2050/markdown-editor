use keyring::Entry;

const SERVICE_NAME: &str = "markdown-editor";
const USERNAME: &str = "github";

pub fn store_github_token(token: &str) -> Result<(), keyring::Error> {
    let entry = Entry::new(SERVICE_NAME, USERNAME)?;
    entry.set_password(token)?;
    Ok(())
}

pub fn read_github_token() -> Result<Option<String>, keyring::Error> {
    let entry = Entry::new(SERVICE_NAME, USERNAME)?;
    match entry.get_password() {
        Ok(token) => Ok(Some(token)),
        Err(keyring::Error::NoEntry) => Ok(None),
        Err(err) => Err(err),
    }
}

pub fn delete_github_token() -> Result<(), keyring::Error> {
    let entry = Entry::new(SERVICE_NAME, USERNAME)?;
    match entry.delete_credential() {
        Ok(()) => Ok(()),
        Err(keyring::Error::NoEntry) => Ok(()),
        Err(err) => Err(err),
    }
}
