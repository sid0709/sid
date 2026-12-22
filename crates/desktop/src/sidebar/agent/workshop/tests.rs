mod chats;
mod kinds;
mod paper;
mod pdfs;

use super::*;
use std::path::PathBuf;

fn desk() -> Desk {
    Desk {
        stopped: Arc::default(),
        events: std::sync::mpsc::channel().0,
    }
}

/// The picture of a PNG.
fn read_by_seeing(png: &[u8]) -> image::RgbImage {
    let picture = image::load_from_memory_with_format(png, image::ImageFormat::Png);
    picture.unwrap().to_rgb8()
}

/// Reads the files named in `SID_READ`, to look at what comes out of real documents.
#[test]
#[ignore = "a tool for looking at documents by hand"]
fn look_at_documents() {
    let files = std::env::var("SID_READ").unwrap_or_default();
    for file in files.split(':').filter(|file| !file.is_empty()) {
        let begun = std::time::Instant::now();
        let read = desk().read(&PathBuf::from(file));
        println!("######## {file} {:?}", begun.elapsed());
        match read {
            Ok(document) => println!("({} pages)\n{}", document.pages, document.words),
            Err(why) => println!("not read: {why}"),
        }
    }
}
