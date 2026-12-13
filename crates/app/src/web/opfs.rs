//! OPFS: the files a browser keeps for one site (the Origin Private File
//! System), out of the user's own folders. Every call is a browser Promise,
//! and `.await` waits for it (Java: a CompletableFuture's `join`, without
//! blocking the page). A file is read whole and written whole: the app
//! keeps one small file, so it needs no worker and no partial writes.

use wasm_bindgen::{JsCast, JsValue};
use wasm_bindgen_futures::JsFuture;
use wasm_bindgen_futures::js_sys::{Error, Promise, Reflect, Uint8Array};
use web_sys::{
    DomException, File, FileSystemDirectoryHandle, FileSystemFileHandle, FileSystemGetFileOptions, FileSystemWritableFileStream,
};

/// The bytes of the file `name`, or `None` when there is no such file.
pub async fn read(name: &str) -> Result<Option<Vec<u8>>, String> {
    let Some(handle) = file(name, false).await? else {
        return Ok(None);
    };
    let file: File = settle(handle.get_file()).await?.unchecked_into();
    let buffer = settle(file.array_buffer()).await?;
    Ok(Some(Uint8Array::new(&buffer).to_vec()))
}

/// Keeps `bytes` as the file `name`, made if it is not there. The browser
/// writes to a copy and puts it in the file's place only on `close`, so a
/// failure part-way leaves the file as it was.
pub async fn write(name: &str, bytes: &[u8]) -> Result<(), String> {
    let Some(handle) = file(name, true).await? else {
        return Err(format!("{name} could not be made"));
    };
    // Safari before 26 keeps these files but has no way to write one whole;
    // calling the missing method would throw through the app, not fail here.
    if !Reflect::has(&handle, &JsValue::from_str("createWritable")).unwrap_or(false) {
        return Err(format!("this browser cannot write {name} (it has no createWritable)"));
    }
    let stream: FileSystemWritableFileStream = settle(handle.create_writable()).await?.unchecked_into();
    // The bytes are copied into the browser's own memory first: the stream
    // reads them later, and the app's memory can move under it meanwhile
    // (WebAssembly memory is replaced when it grows).
    let copy = Uint8Array::from(bytes);
    settle(stream.write_with_js_u8_array(&copy).map_err(problem)?).await?;
    settle(stream.close()).await?;
    Ok(())
}

/// The handle of the file `name` in this site's storage, made when
/// `create`; `None` when it is not there and was not to be made.
async fn file(name: &str, create: bool) -> Result<Option<FileSystemFileHandle>, String> {
    let window = web_sys::window().ok_or("this page has no window, so no storage")?;
    let storage = window.navigator().storage();
    // A page that is not a secure context (plain http to another machine's
    // address) has no storage; calling into it would throw through the app.
    if storage.is_undefined() {
        return Err("this page has no storage (it needs https, or localhost)".into());
    }
    let root: FileSystemDirectoryHandle = settle(storage.get_directory()).await?.unchecked_into();
    let options = FileSystemGetFileOptions::new();
    options.set_create(create);
    match JsFuture::from(root.get_file_handle_with_options(name, &options)).await {
        Ok(handle) => Ok(Some(handle.unchecked_into())),
        Err(error) if is_not_found(&error) => Ok(None),
        Err(error) => Err(problem(error)),
    }
}

/// Waits for a browser Promise; a rejection becomes one line of text.
async fn settle(promise: Promise) -> Result<JsValue, String> {
    JsFuture::from(promise).await.map_err(problem)
}

/// A browser error as one line: its name and message.
fn problem(error: JsValue) -> String {
    if let Some(error) = error.dyn_ref::<DomException>() {
        return format!("{}: {}", error.name(), error.message());
    }
    if let Some(error) = error.dyn_ref::<Error>() {
        return format!("{}: {}", error.name(), error.message());
    }
    format!("{error:?}")
}

/// The browser's answer for a file that is not there.
fn is_not_found(error: &JsValue) -> bool {
    error.dyn_ref::<DomException>().is_some_and(|error| error.name() == "NotFoundError")
}
