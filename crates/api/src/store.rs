use std::time::Duration;

use futures::TryStreamExt;
use mongodb::{
    Client, Database,
    bson::{Bson, Document, doc, oid::ObjectId},
    options::ClientOptions,
};

/// The collections, under the names Mongoose gave them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Collection {
    Projects,
    Skills,
    Experiences,
    Certifications,
}

impl Collection {
    fn name(self) -> &'static str {
        match self {
            Collection::Projects => "projects",
            Collection::Skills => "skills",
            Collection::Experiences => "experiences",
            Collection::Certifications => "certifications",
        }
    }
}

type Result<T> = std::result::Result<T, mongodb::error::Error>;

#[derive(Clone)]
pub enum Store {
    Mongo(Database),
    #[cfg(test)]
    Memory(std::sync::Arc<std::sync::Mutex<Vec<(Collection, Document)>>>),
}

impl Store {
    /// Prepares the client. The driver connects on first use, so the API still
    /// starts, and answers 503, while the database is unreachable.
    pub async fn connect(uri: &str) -> Result<Store> {
        let mut options = ClientOptions::parse(uri).await?;
        options.server_selection_timeout = Some(Duration::from_secs(8));
        let client = Client::with_options(options)?;
        // Mongoose falls back to "test" when the URI names no database.
        let db = client.default_database().unwrap_or_else(|| client.database("test"));
        Ok(Store::Mongo(db))
    }

    pub async fn all(&self, from: Collection) -> Result<Vec<Document>> {
        let docs = match self {
            Store::Mongo(db) => {
                db.collection::<Document>(from.name())
                    .find(doc! {})
                    .await?
                    .try_collect::<Vec<Document>>()
                    .await?
            }
            #[cfg(test)]
            Store::Memory(m) => {
                m.lock().unwrap().iter().filter(|(c, _)| *c == from).map(|(_, d)| d.clone()).collect()
            }
        };
        Ok(docs.into_iter().map(with_text_id).collect())
    }

    pub async fn one(&self, from: Collection, id: ObjectId) -> Result<Option<Document>> {
        let found = match self {
            Store::Mongo(db) => db.collection::<Document>(from.name()).find_one(doc! { "_id": id }).await?,
            #[cfg(test)]
            Store::Memory(m) => {
                m.lock().unwrap().iter().find(|(c, d)| *c == from && has(d, id)).map(|(_, d)| d.clone())
            }
        };
        Ok(found.map(with_text_id))
    }

    pub async fn insert(&self, into: Collection, mut document: Document) -> Result<ObjectId> {
        let id = ObjectId::new();
        document.insert("_id", id);
        match self {
            Store::Mongo(db) => {
                db.collection::<Document>(into.name()).insert_one(document).await?;
            }
            #[cfg(test)]
            Store::Memory(m) => m.lock().unwrap().push((into, document)),
        }
        Ok(id)
    }

    /// Sets the given fields and leaves the others alone. False if nothing has this id.
    pub async fn update(&self, on: Collection, id: ObjectId, fields: Document) -> Result<bool> {
        match self {
            Store::Mongo(db) => Ok(db
                .collection::<Document>(on.name())
                .update_one(doc! { "_id": id }, doc! { "$set": fields })
                .await?
                .matched_count
                > 0),
            #[cfg(test)]
            Store::Memory(m) => {
                let mut m = m.lock().unwrap();
                let Some((_, d)) = m.iter_mut().find(|(c, d)| *c == on && has(d, id)) else {
                    return Ok(false);
                };
                d.extend(fields);
                Ok(true)
            }
        }
    }

    pub async fn delete(&self, from: Collection, id: ObjectId) -> Result<bool> {
        match self {
            Store::Mongo(db) => {
                Ok(db.collection::<Document>(from.name()).delete_one(doc! { "_id": id }).await?.deleted_count
                    > 0)
            }
            #[cfg(test)]
            Store::Memory(m) => {
                let mut m = m.lock().unwrap();
                let before = m.len();
                m.retain(|(c, d)| !(*c == from && has(d, id)));
                Ok(m.len() < before)
            }
        }
    }
}

#[cfg(test)]
fn has(d: &Document, id: ObjectId) -> bool {
    d.get_object_id("_id").is_ok_and(|x| x == id)
}

/// The site reads `_id` as a plain hex string, not as `{ "$oid": ... }`.
fn with_text_id(mut d: Document) -> Document {
    if let Some(Bson::ObjectId(id)) = d.get("_id") {
        let hex = id.to_hex();
        d.insert("_id", hex);
    }
    d
}
