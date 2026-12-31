//! The key in the Secret Service of the desktop (GNOME Keyring, KWallet, KeePassXC), over D-Bus.
//!
//! The key crosses the session bus as it is (the "plain" session of the specification). Only programs of the same
//! user can listen there, and those can ask for the key themselves.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc;
use std::time::Duration;

use zbus::blocking::{connection, Connection, Proxy};
use zbus::zvariant::{ObjectPath, OwnedObjectPath, OwnedValue, Value};

const SERVICE: &str = "org.freedesktop.secrets";
const PATH: &str = "/org/freedesktop/secrets";
const MANAGER: &str = "org.freedesktop.Secret.Service";
const ITEM: &str = "org.freedesktop.Secret.Item";
const LABEL: &str = "Parallax recording key";
/// How long one call is waited for.
const ANSWER_WAIT: Duration = Duration::from_secs(10);
/// How long the user has to type the password of their keyring.
const PROMPT_WAIT: Duration = Duration::from_secs(120);

/// A secret as the specification sends it: session, parameters, value and content type.
type Secret = (OwnedObjectPath, Vec<u8>, Vec<u8>, String);

fn no_store(error: zbus::Error) -> String {
    format!("No key store answered (the Secret Service, as GNOME Keyring or KWallet have it): {error}")
}

fn call<B>(
    bus: &Connection,
    path: &str,
    interface: &str,
    method: &str,
    body: &B,
) -> Result<zbus::Message, String>
where
    B: serde::Serialize + zbus::zvariant::DynamicType,
{
    bus.call_method(Some(SERVICE), path, Some(interface), method, body)
        .map_err(no_store)
}

fn read<T>(message: zbus::Message) -> Result<T, String>
where
    T: for<'a> serde::Deserialize<'a> + zbus::zvariant::Type,
{
    message.body().deserialize().map_err(no_store)
}

/// The key, or with `make` a new one if the store has none. Without `make` nothing is created and nobody is asked for
/// a password.
pub fn key(make: bool) -> Result<[u8; 32], String> {
    let bus = connection::Builder::session()
        .and_then(|bus| bus.method_timeout(ANSWER_WAIT).build())
        .map_err(no_store)?;
    let attributes = HashMap::from([("application", "app.parallax.desktop"), ("use", "recording")]);
    let session = call(&bus, PATH, MANAGER, "OpenSession", &("plain", Value::from("")))?;
    let (_, session): (OwnedValue, OwnedObjectPath) = read(session)?;
    let (item, made) = match find(&bus, &attributes)? {
        Some((item, false)) => (item, false),
        Some((item, true)) => {
            if !make {
                return Err("The keyring is locked.".to_string());
            }
            unlock(&bus, &item)?;
            (item, false)
        }
        None => {
            if !make {
                return Err("The keyring is locked, or has no recording key yet.".to_string());
            }
            let collection = default_collection(&bus)?;
            unlock(&bus, &collection)?;
            // Some stores show nothing of what is in a locked keyring. A second key would make the first useless.
            match find(&bus, &attributes)? {
                Some((item, locked)) => {
                    if locked {
                        unlock(&bus, &item)?;
                    }
                    (item, false)
                }
                None => (create(&bus, &collection, &session, &attributes)?, true),
            }
        }
    };
    let secret = call(&bus, item.as_str(), ITEM, "GetSecret", &(&session,))?;
    let (_, _, value, _): Secret = read(secret)?;
    if is_stored_in_the_open() {
        if made {
            let _ = call(&bus, item.as_str(), ITEM, "Delete", &());
        }
        return Err(
            "Your keyring has no password, so the key would lie readable on the disk. Give the keyring a password."
                .to_string(),
        );
    }
    value
        .try_into()
        .map_err(|_| "The recording key in the keyring is damaged.".to_string())
}

/// The first item with these attributes, and whether it is locked.
fn find(
    bus: &Connection,
    attributes: &HashMap<&str, &str>,
) -> Result<Option<(OwnedObjectPath, bool)>, String> {
    let found = call(bus, PATH, MANAGER, "SearchItems", &(attributes,))?;
    let (open, locked): (Vec<OwnedObjectPath>, Vec<OwnedObjectPath>) = read(found)?;
    let open = open.into_iter().next().map(|item| (item, false));
    Ok(open.or_else(|| locked.into_iter().next().map(|item| (item, true))))
}

fn default_collection(bus: &Connection) -> Result<OwnedObjectPath, String> {
    let collection: OwnedObjectPath = read(call(bus, PATH, MANAGER, "ReadAlias", &("default",))?)?;
    if collection.as_str() == "/" {
        return Err("There is no default keyring to keep the key in. Make one first.".to_string());
    }
    Ok(collection)
}

fn create(
    bus: &Connection,
    collection: &OwnedObjectPath,
    session: &OwnedObjectPath,
    attributes: &HashMap<&str, &str>,
) -> Result<OwnedObjectPath, String> {
    let mut key = [0_u8; 32];
    getrandom::fill(&mut key).map_err(|_| "No random bytes to make a key from.".to_string())?;
    let properties = HashMap::from([
        ("org.freedesktop.Secret.Item.Label", Value::from(LABEL)),
        (
            "org.freedesktop.Secret.Item.Attributes",
            Value::from(attributes.clone()),
        ),
    ]);
    let no_parameters: &[u8] = &[];
    let secret = (session, no_parameters, &key[..], "application/octet-stream");
    let made = call(
        bus,
        collection.as_str(),
        "org.freedesktop.Secret.Collection",
        "CreateItem",
        &(properties, secret, false),
    )?;
    let (item, prompt): (OwnedObjectPath, OwnedObjectPath) = read(made)?;
    if item.as_str() != "/" {
        return Ok(item);
    }
    let result = ask(bus, &prompt)?;
    ObjectPath::try_from(result)
        .map(Into::into)
        .map_err(|_| "The keyring did not keep the key.".to_string())
}

fn unlock(bus: &Connection, what: &OwnedObjectPath) -> Result<(), String> {
    let asked = call(bus, PATH, MANAGER, "Unlock", &(vec![what],))?;
    let (_, prompt): (Vec<OwnedObjectPath>, OwnedObjectPath) = read(asked)?;
    if prompt.as_str() == "/" {
        return Ok(());
    }
    ask(bus, &prompt).map(drop)
}

/// Lets the key store show its own window, and waits for the answer.
fn ask(bus: &Connection, prompt: &OwnedObjectPath) -> Result<OwnedValue, String> {
    const REFUSED: &str = "The keyring was not unlocked.";
    let proxy = Proxy::new(
        bus,
        SERVICE,
        prompt.clone(),
        "org.freedesktop.Secret.Prompt",
    )
    .map_err(no_store)?;
    let mut completed = proxy.receive_signal("Completed").map_err(no_store)?;
    proxy
        .call_method("Prompt", &("",))
        .map_err(no_store)?;
    let (send, receive) = mpsc::channel();
    std::thread::spawn(move || {
        if let Some(signal) = completed.next() {
            let _ = send.send(signal.body().deserialize::<(bool, OwnedValue)>().ok());
        }
    });
    match receive.recv_timeout(PROMPT_WAIT) {
        Ok(Some((false, result))) => Ok(result),
        _ => Err(REFUSED.to_string()),
    }
}

/// GNOME Keyring writes a keyring without a password as readable text, label and secret included. An encrypted one
/// shows neither. Other key stores cannot be checked this way.
fn is_stored_in_the_open() -> bool {
    let data = std::env::var_os("XDG_DATA_HOME")
        .map(PathBuf::from)
        .or_else(|| Some(PathBuf::from(std::env::var_os("HOME")?).join(".local/share")));
    let Some(files) = data.and_then(|data| std::fs::read_dir(data.join("keyrings")).ok()) else {
        return false;
    };
    files.flatten().any(|file| {
        let bytes = std::fs::read(file.path()).unwrap_or_default();
        bytes
            .windows(LABEL.len())
            .any(|part| part == LABEL.as_bytes())
    })
}
