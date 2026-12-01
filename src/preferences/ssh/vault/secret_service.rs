use std::collections::HashMap;
use std::io;
use std::time::Duration;

use zbus::blocking::{Connection, Proxy, connection};
use zbus::zvariant::{
    DynamicDeserialize, DynamicType, ObjectPath, OwnedObjectPath, OwnedValue, Value,
};

use crate::secret::wipe;

const DESTINATION: &str = "org.freedesktop.secrets";
const SERVICE_PATH: &str = "/org/freedesktop/secrets";
const DEFAULT_ALIAS: &str = "default";
const LOGIN_COLLECTION: &str = "/org/freedesktop/secrets/collection/login";
const METHOD_TIMEOUT: Duration = Duration::from_secs(3);
const SERVICE: &str = "org.freedesktop.Secret.Service";
const COLLECTION: &str = "org.freedesktop.Secret.Collection";
const ITEM: &str = "org.freedesktop.Secret.Item";
const LABEL: &str = "org.freedesktop.Secret.Item.Label";
const ATTRIBUTES: &str = "org.freedesktop.Secret.Item.Attributes";
const PLAIN: &str = "plain";
const CONTENT_TYPE: &str = "text/plain; charset=utf8";
const APPLICATION: &str = "trame";
const NULL_PATH: &str = "/";

type Secret<'a> = (ObjectPath<'a>, &'a [u8], &'a [u8], &'a str);
type OwnedSecret = (OwnedObjectPath, Vec<u8>, Vec<u8>, String);

struct Keyring {
    connection: Connection,
    session: OwnedObjectPath,
}

impl Keyring {
    fn open() -> io::Result<Self> {
        let connection = connection::Builder::session()
            .and_then(|builder| builder.method_timeout(METHOD_TIMEOUT).build())
            .map_err(io::Error::other)?;
        let service = Proxy::new(&connection, DESTINATION, SERVICE_PATH, SERVICE)
            .map_err(io::Error::other)?;
        let (_, session): (OwnedValue, OwnedObjectPath) = service
            .call("OpenSession", &(PLAIN, Value::from("")))
            .map_err(io::Error::other)?;
        Ok(Self {
            connection,
            session,
        })
    }

    fn call<B, R>(&self, path: &str, interface: &str, method: &str, body: &B) -> io::Result<R>
    where
        B: serde::Serialize + DynamicType,
        R: for<'d> DynamicDeserialize<'d>,
    {
        Proxy::new(&self.connection, DESTINATION, path, interface)
            .and_then(|proxy| proxy.call(method, body))
            .map_err(io::Error::other)
    }

    fn search(&self, key: &str) -> io::Result<(Vec<OwnedObjectPath>, Vec<OwnedObjectPath>)> {
        self.call(SERVICE_PATH, SERVICE, "SearchItems", &attributes(key))
    }

    fn collection(&self) -> io::Result<String> {
        let alias: OwnedObjectPath =
            self.call(SERVICE_PATH, SERVICE, "ReadAlias", &(DEFAULT_ALIAS,))?;
        Ok(match alias.as_str() {
            NULL_PATH => LOGIN_COLLECTION.to_owned(),
            path => path.to_owned(),
        })
    }

    fn store(&self, key: &str, secret: &str) -> io::Result<()> {
        let mut properties = HashMap::new();
        properties.insert(LABEL, Value::from(key));
        properties.insert(ATTRIBUTES, Value::from(attributes(key)));
        let secret: Secret = (self.session.as_ref(), &[], secret.as_bytes(), CONTENT_TYPE);
        let body = (properties, secret, true);
        let created: (OwnedObjectPath, OwnedObjectPath) =
            self.call(&self.collection()?, COLLECTION, "CreateItem", &body)?;
        unprompted(&created.1)
    }

    fn load(&self, key: &str) -> io::Result<Option<String>> {
        let (unlocked, locked) = self.search(key)?;
        let Some(item) = unlocked.first() else {
            return match locked.is_empty() {
                true => Ok(None),
                false => Err(locked_keyring()),
            };
        };
        let session = (self.session.as_ref(),);
        let (_, mut parameters, value, _): OwnedSecret =
            self.call(item.as_str(), ITEM, "GetSecret", &session)?;
        wipe(&mut parameters);
        match String::from_utf8(value) {
            Ok(text) => Ok(Some(text)),
            Err(error) => {
                wipe(&mut error.into_bytes());
                Err(io::Error::from(io::ErrorKind::InvalidData))
            }
        }
    }

    fn forget(&self, key: &str) -> io::Result<()> {
        let (unlocked, locked) = self.search(key)?;
        for item in &unlocked {
            let prompt: OwnedObjectPath = self.call(item.as_str(), ITEM, "Delete", &())?;
            unprompted(&prompt)?;
        }
        match locked.is_empty() {
            true => Ok(()),
            false => Err(locked_keyring()),
        }
    }
}

fn attributes(key: &str) -> HashMap<&str, &str> {
    HashMap::from([("application", APPLICATION), ("key", key)])
}

fn unprompted(prompt: &OwnedObjectPath) -> io::Result<()> {
    match prompt.as_str() {
        NULL_PATH => Ok(()),
        _ => Err(locked_keyring()),
    }
}

fn locked_keyring() -> io::Error {
    io::Error::new(io::ErrorKind::PermissionDenied, "the keyring is locked")
}

pub(super) fn store(key: &str, _user: &str, secret: &str) -> io::Result<()> {
    Keyring::open()?.store(key, secret)
}

pub(super) fn load(key: &str) -> Option<String> {
    Keyring::open()
        .and_then(|keyring| keyring.load(key))
        .unwrap_or_else(|error| {
            crate::log_error!("the password of {key} could not be read: {error}");
            None
        })
}

pub(super) fn forget(key: &str) -> io::Result<()> {
    Keyring::open()?.forget(key)
}
