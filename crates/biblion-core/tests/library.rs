use std::io::{Cursor, Write};
use std::path::Path;

use biblion_core::scanner::ScanOptions;
use biblion_core::{BookQuery, Library, Metadata, SortBy};
use zip::write::SimpleFileOptions;

fn cover_jpeg(seed: u8) -> Vec<u8> {
    let img = image::RgbImage::from_fn(400, 600, |x, y| image::Rgb([seed, (x % 255) as u8, (y % 255) as u8]));
    let mut out = Cursor::new(Vec::new());
    image::DynamicImage::ImageRgb8(img).write_to(&mut out, image::ImageFormat::Jpeg).unwrap();
    out.into_inner()
}

fn write_epub(path: &Path, title: &str, author: &str, seed: u8) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut zip = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
    let o = SimpleFileOptions::default();
    zip.start_file("mimetype", o).unwrap();
    zip.write_all(b"application/epub+zip").unwrap();
    zip.start_file("META-INF/container.xml", o).unwrap();
    zip.write_all(br#"<container><rootfiles><rootfile full-path="content.opf"/></rootfiles></container>"#).unwrap();
    zip.start_file("content.opf", o).unwrap();
    write!(zip, r#"<package xmlns="http://www.idpf.org/2007/opf" version="3.0"><metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>{title}</dc:title><dc:creator>{author}</dc:creator></metadata><manifest><item id="c" href="img/c.jpg" media-type="image/jpeg" properties="cover-image"/></manifest></package>"#).unwrap();
    zip.start_file("img/c.jpg", o).unwrap();
    zip.write_all(&cover_jpeg(seed)).unwrap();
    zip.finish().unwrap();
}

fn scan(lib: &Library, root: &Path) -> biblion_core::scanner::ScanReport {
    lib.scan(&ScanOptions { roots: vec![root.to_path_buf()], ..Default::default() }, &|_| {}).unwrap()
}

fn find(lib: &Library, text: &str) -> Vec<biblion_core::BookSummary> {
    lib.list_books(&BookQuery { text: Some(text.into()), sort: SortBy::Relevance, include_missing: true, ..Default::default() })
        .unwrap()
        .items
}

#[test]
fn full_lifecycle() {
    let tmp = tempfile::tempdir().unwrap();
    let books = tmp.path().join("books");
    let lib = Library::open(tmp.path().join("data")).unwrap();

    write_epub(&books.join("a.epub"), "Cien años de soledad", "Gabriel García Márquez", 1);
    write_epub(&books.join("b.epub"), "Rayuela", "Julio Cortázar", 2);
    write_epub(&books.join("c.epub"), "Ficciones", "Jorge Luis Borges", 3);

    let r = scan(&lib, &books);
    assert_eq!((r.found, r.added, r.errors, r.covers), (3, 3, 0, 3));

    // Accent-insensitive prefix search
    let hits = find(&lib, "garcia sole");
    assert_eq!(hits.len(), 1);
    assert_eq!(hits[0].title, "Cien años de soledad");
    assert!(hits[0].has_cover);
    let a_id = hits[0].id;
    assert!(lib.thumbnail_path(hits[0].cover_key.as_ref().unwrap()).is_file());

    lib.set_progress(a_id, "epubcfi(/6/4!/4/2)", 0.42, false).unwrap();
    lib.set_favorite(a_id, true).unwrap();

    // Move + rename A, remove B
    std::fs::create_dir_all(books.join("moved")).unwrap();
    std::fs::rename(books.join("a.epub"), books.join("moved/García - Cien años.epub")).unwrap();
    std::fs::rename(books.join("b.epub"), tmp.path().join("b-fuera.epub")).unwrap();

    let r = scan(&lib, &books);
    assert_eq!(r.found, 2);
    assert_eq!(r.missing, 1, "{r:?}");
    let a = lib.get_book(a_id).unwrap();
    assert!(a.path.ends_with("García - Cien años.epub"), "a moved book keeps its id");
    assert_eq!(a.progress.unwrap().percent, 0.42, "and its progress");
    assert!(a.favorite);
    assert_eq!(lib.list_books(&BookQuery::default()).unwrap().total, 2, "missing books are not listed");

    // Manual edit: a forced rescan does not overwrite it
    lib.update_metadata(a_id, Metadata { title: Some("Cien años de soledad (ed. especial)".into()), authors: vec!["G. García Márquez".into()], ..Default::default() }).unwrap();
    lib.scan(&ScanOptions { roots: vec![books.clone()], force: true, ..Default::default() }, &|_| {}).unwrap();
    assert_eq!(lib.get_book(a_id).unwrap().metadata.title.as_deref(), Some("Cien años de soledad (ed. especial)"));
    assert_eq!(find(&lib, "especial").len(), 1, "FTS reflects the edit");

    // B comes back: revived with the same id
    let b_id = find(&lib, "rayuela")[0].id;
    std::fs::rename(tmp.path().join("b-fuera.epub"), books.join("b.epub")).unwrap();
    let r = scan(&lib, &books);
    assert_eq!(r.missing, 0);
    assert!(!lib.get_book(b_id).unwrap().missing);

    // Shelves
    let shelf = lib.create_shelf("Latin American Boom").unwrap();
    lib.add_to_shelf(shelf, a_id).unwrap();
    lib.add_to_shelf(shelf, b_id).unwrap();
    assert_eq!(lib.list_books(&BookQuery { shelf_id: Some(shelf), ..Default::default() }).unwrap().total, 2);
    assert_eq!(lib.list_books(&BookQuery { reading_only: true, ..Default::default() }).unwrap().total, 1);
}

#[test]
fn corrupt_and_odd_files_do_not_break_scan() {
    let tmp = tempfile::tempdir().unwrap();
    let books = tmp.path().join("books");
    std::fs::create_dir_all(&books).unwrap();
    std::fs::write(books.join("Author X - Empty.epub"), b"").unwrap();
    std::fs::write(books.join("junk.pdf"), b"%PDF-1.4 this is not a pdf").unwrap();
    std::fs::write(books.join("fake.cbr"), b"neither rar nor zip").unwrap();
    std::fs::write(books.join("broken.mobi"), vec![0u8; 100]).unwrap();
    std::fs::write(books.join("ignored.txt"), b"hello").unwrap();
    // a .cbr that is really a zip (very common)
    {
        let mut zip = zip::ZipWriter::new(std::fs::File::create(books.join("Series 01.cbr")).unwrap());
        zip.start_file("p1.jpg", SimpleFileOptions::default()).unwrap();
        zip.write_all(&cover_jpeg(9)).unwrap();
        zip.finish().unwrap();
    }
    let lib = Library::open(tmp.path().join("data")).unwrap();
    let r = scan(&lib, &books);
    assert_eq!(r.found, 5);
    assert_eq!(r.errors, 4);
    let empty = find(&lib, "empty");
    assert_eq!(empty[0].authors, vec!["Author X"], "metadata from the file name");
    let comic = &find(&lib, "series")[0];
    assert!(comic.has_cover, "detects a zip inside a .cbr");
    assert_eq!(lib.comic_pages(comic.id).unwrap(), vec!["p1.jpg"]);
}

#[test]
fn reads_work_while_scanning() {
    let tmp = tempfile::tempdir().unwrap();
    let books = tmp.path().join("books");
    for i in 0..300 {
        write_epub(&books.join(format!("{i}.epub")), &format!("Book {i}"), "Some Author", (i % 200) as u8);
    }
    let lib = std::sync::Arc::new(Library::open(tmp.path().join("data")).unwrap());
    let reader = {
        let lib = lib.clone();
        std::thread::spawn(move || {
            let mut reads = 0;
            while lib.is_scanning() || reads == 0 {
                lib.list_books(&BookQuery::default()).unwrap();
                lib.stats().unwrap();
                reads += 1;
            }
            reads
        })
    };
    let r = scan(&lib, &books);
    assert_eq!(r.added, 300);
    assert!(reader.join().unwrap() > 0);
    assert!(lib.scan(&ScanOptions { roots: vec![books.clone()], ..Default::default() }, &|_| {}).is_ok());
}

#[test]
fn user_writes_do_not_wait_for_a_scan() {
    let tmp = tempfile::tempdir().unwrap();
    let books = tmp.path().join("books");
    write_epub(&books.join("first.epub"), "First", "Some Author", 1);
    let lib = std::sync::Arc::new(Library::open(tmp.path().join("data")).unwrap());
    scan(&lib, &books);
    let id = find(&lib, "first")[0].id;
    for i in 0..50 {
        write_epub(&books.join(format!("{i}.epub")), &format!("Book {i}"), "Some Author", i as u8);
    }

    // While the scan is running, save progress from another thread (as the
    // reader does) and require it to finish long before the scan would.
    let saved = std::sync::Mutex::new(None);
    let on_event = |ev: biblion_core::scanner::ScanEvent| {
        if !matches!(ev, biblion_core::scanner::ScanEvent::Processing { done: 0, .. }) {
            return;
        }
        let (tx, rx) = std::sync::mpsc::channel();
        let lib = lib.clone();
        std::thread::spawn(move || {
            let _ = tx.send(lib.set_progress(id, "epubcfi(/6/2)", 0.25, false).is_ok()
                && lib.set_favorite(id, true).is_ok());
        });
        *saved.lock().unwrap() = Some(rx.recv_timeout(std::time::Duration::from_secs(5)));
    };
    lib.scan(&ScanOptions { roots: vec![books.clone()], ..Default::default() }, &on_event).unwrap();

    assert_eq!(*saved.lock().unwrap(), Some(Ok(true)), "user writes blocked by the scan");
    let book = lib.get_book(id).unwrap();
    assert_eq!(book.progress.unwrap().locator, "epubcfi(/6/2)");
    assert!(book.favorite);
}

#[test]
fn finished_filter_and_book_shelves() {
    let tmp = tempfile::tempdir().unwrap();
    let books = tmp.path().join("books");
    for (i, t) in ["Alpha", "Beta", "Gamma"].iter().enumerate() {
        write_epub(&books.join(format!("{t}.epub")), t, "Some Author", i as u8);
    }
    let lib = Library::open(tmp.path().join("data")).unwrap();
    scan(&lib, &books);
    let id = |t: &str| find(&lib, t)[0].id;

    lib.set_progress(id("alpha"), "a", 0.4, false).unwrap();
    lib.set_progress(id("beta"), "b", 1.0, true).unwrap();
    let list = |q: BookQuery| lib.list_books(&q).unwrap();
    let reading = list(BookQuery { reading_only: true, limit: 10, ..Default::default() });
    let finished = list(BookQuery { finished_only: true, limit: 10, ..Default::default() });
    assert_eq!((reading.total, reading.items[0].title.as_str()), (1, "Alpha"));
    assert_eq!((finished.total, finished.items[0].title.as_str()), (1, "Beta"));

    let to_read = lib.create_shelf("To read").unwrap();
    let other = lib.create_shelf("Classics").unwrap();
    lib.add_to_shelf(to_read, id("gamma")).unwrap();
    lib.add_to_shelf(other, id("gamma")).unwrap();
    let mut shelves = lib.book_shelves(id("gamma")).unwrap();
    shelves.sort();
    assert_eq!(shelves, vec![to_read, other]);
    assert!(lib.book_shelves(id("alpha")).unwrap().is_empty());
}

#[test]
fn recently_added_follows_file_dates_on_first_import() {
    use std::time::{Duration, SystemTime};
    let tmp = tempfile::tempdir().unwrap();
    let books = tmp.path().join("books");
    let day = Duration::from_secs(86_400);
    let ago = |days: u32| SystemTime::now() - day * days;
    for (name, days) in [("Old", 300), ("Middle", 30), ("Recent", 2)] {
        let path = books.join(format!("{name}.epub"));
        write_epub(&path, name, "Some Author", 1);
        std::fs::File::options().write(true).open(&path).unwrap().set_modified(ago(days)).unwrap();
    }
    let lib = Library::open(tmp.path().join("data")).unwrap();
    scan(&lib, &books);
    let recent = |lib: &Library| -> Vec<String> {
        lib.list_books(&BookQuery { sort: SortBy::AddedDesc, limit: 10, ..Default::default() })
            .unwrap()
            .items
            .into_iter()
            .map(|b| b.title)
            .collect()
    };
    assert_eq!(recent(&lib), ["Recent", "Middle", "Old"]);

    // Later additions count from when they show up, whatever their file date.
    std::thread::sleep(Duration::from_millis(1100));
    let late = books.join("Late.epub");
    write_epub(&late, "Late", "Some Author", 2);
    std::fs::File::options().write(true).open(&late).unwrap().set_modified(ago(1000)).unwrap();
    scan(&lib, &books);
    assert_eq!(recent(&lib), ["Late", "Recent", "Middle", "Old"]);
}

#[test]
fn full_epub_metadata_is_stored() {
    let tmp = tempfile::tempdir().unwrap();
    let path = tmp.path().join("books/rich.epub");
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut zip = zip::ZipWriter::new(std::fs::File::create(&path).unwrap());
    let o = SimpleFileOptions::default();
    zip.start_file("mimetype", o).unwrap();
    zip.write_all(b"application/epub+zip").unwrap();
    zip.start_file("META-INF/container.xml", o).unwrap();
    zip.write_all(br#"<container><rootfiles><rootfile full-path="content.opf"/></rootfiles></container>"#).unwrap();
    zip.start_file("content.opf", o).unwrap();
    zip.write_all(br##"<package xmlns="http://www.idpf.org/2007/opf" version="3.0"><metadata xmlns:dc="http://purl.org/dc/elements/1.1/" xmlns:opf="http://www.idpf.org/2007/opf">
      <dc:title id="t">Rayuela</dc:title><dc:title id="s">Una novela</dc:title><meta refines="#s" property="title-type">subtitle</meta>
      <dc:creator>Julio Cortazar</dc:creator><dc:contributor opf:role="trl">Gregory Rabassa</dc:contributor>
      <dc:identifier>urn:uuid:11111111-2222-3333-4444-555555555555</dc:identifier><dc:identifier opf:scheme="ISBN">9788437604572</dc:identifier>
      <dc:rights>Public domain</dc:rights><meta property="dcterms:modified">2021-06-01T00:00:00Z</meta>
    </metadata></package>"##).unwrap();
    zip.finish().unwrap();

    let lib = Library::open(tmp.path().join("data")).unwrap();
    scan(&lib, &tmp.path().join("books"));
    let id = find(&lib, "rayuela")[0].id;
    let m = lib.get_book(id).unwrap().metadata;
    assert_eq!(m.subtitle.as_deref(), Some("Una novela"));
    assert_eq!(m.contributors, vec![biblion_core::Contributor { name: "Gregory Rabassa".into(), role: "trl".into() }]);
    assert_eq!(m.identifiers.iter().map(|i| i.scheme.as_str()).collect::<Vec<_>>(), ["uuid", "isbn"]);
    assert_eq!(m.isbn.as_deref(), Some("9788437604572"));
    assert_eq!(m.rights.as_deref(), Some("Public domain"));
    assert_eq!(m.modified.as_deref(), Some("2021-06-01T00:00:00Z"));
    assert_eq!(m.format_version.as_deref(), Some("EPUB 3.0"));
}

fn write_epub_with_text(path: &Path, title: &str, chapters: &[&str]) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut zip = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
    let o = SimpleFileOptions::default();
    zip.start_file("mimetype", o).unwrap();
    zip.write_all(b"application/epub+zip").unwrap();
    zip.start_file("META-INF/container.xml", o).unwrap();
    zip.write_all(br#"<container><rootfiles><rootfile full-path="OEBPS/content.opf"/></rootfiles></container>"#).unwrap();
    let items: String = (0..chapters.len())
        .map(|i| format!(r#"<item id="c{i}" href="text/c{i}.xhtml" media-type="application/xhtml+xml"/>"#))
        .collect();
    let spine: String = (0..chapters.len()).map(|i| format!(r#"<itemref idref="c{i}"/>"#)).collect();
    let nav: String = (0..chapters.len()).map(|i| format!(r#"<li><a href="text/c{i}.xhtml">Chapter {i}</a></li>"#)).collect();
    zip.start_file("OEBPS/content.opf", o).unwrap();
    write!(zip, r#"<package xmlns="http://www.idpf.org/2007/opf" version="3.0"><metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>{title}</dc:title></metadata>
      <manifest><item id="nav" href="nav.xhtml" media-type="application/xhtml+xml" properties="nav"/>{items}
      <item id="i1" href="img/a.jpg" media-type="image/jpeg"/><item id="i2" href="img/b.png" media-type="image/png"/></manifest>
      <spine>{spine}</spine></package>"#).unwrap();
    zip.start_file("OEBPS/nav.xhtml", o).unwrap();
    write!(zip, r#"<html xmlns:epub="http://www.idpf.org/2007/ops"><body><nav epub:type="toc"><ol>{nav}</ol></nav></body></html>"#).unwrap();
    for (i, text) in chapters.iter().enumerate() {
        zip.start_file(format!("OEBPS/text/c{i}.xhtml"), o).unwrap();
        write!(zip, "<html><head><title>Ignored title</title><style>p {{ color: red }}</style></head><body><h1>Chapter</h1><p>{text}</p><script>var notWords = 1;</script></body></html>").unwrap();
    }
    zip.finish().unwrap();
}

#[test]
fn analyze_counts_words_chapters_and_images() {
    let tmp = tempfile::tempdir().unwrap();
    let books = tmp.path().join("books");
    let path = books.join("counted.epub");
    // 1 + 9 words, 1 + 5 words (the <h1> counts, <title>/<style>/<script> don't).
    write_epub_with_text(&path, "Counted", &["One two three four five six seven eight nine", "Ten &amp; eleven, twelve"]);
    let lib = Library::open(tmp.path().join("data")).unwrap();
    scan(&lib, &books);
    let id = find(&lib, "counted")[0].id;

    let stats = lib.analyze(id).unwrap();
    assert_eq!(stats.words, 1 + 9 + 1 + 3);
    assert_eq!(stats.chapters, 2);
    assert_eq!(stats.images, 2);
    assert!(stats.characters > 50);
    assert_eq!(stats.reading_minutes, 1);
    // Cached until the file changes.
    assert_eq!(lib.book_stats(id).unwrap(), Some(stats.clone()));

    std::thread::sleep(std::time::Duration::from_millis(1100));
    write_epub_with_text(&path, "Counted", &["Only four words here"]);
    scan(&lib, &books);
    assert_eq!(lib.book_stats(id).unwrap(), None, "stats of the old file must not be reused");
    assert_eq!(lib.analyze(id).unwrap().words, 5);
}

fn write_tagged_epub(path: &Path, title: &str, language: &str, subjects: &[&str]) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut zip = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
    let o = SimpleFileOptions::default();
    zip.start_file("mimetype", o).unwrap();
    zip.write_all(b"application/epub+zip").unwrap();
    zip.start_file("META-INF/container.xml", o).unwrap();
    zip.write_all(br#"<container><rootfiles><rootfile full-path="content.opf"/></rootfiles></container>"#).unwrap();
    let subjects: String = subjects.iter().map(|s| format!("<dc:subject>{s}</dc:subject>")).collect();
    zip.start_file("content.opf", o).unwrap();
    write!(zip, r#"<package xmlns="http://www.idpf.org/2007/opf" version="3.0"><metadata xmlns:dc="http://purl.org/dc/elements/1.1/"><dc:title>{title}</dc:title><dc:language>{language}</dc:language>{subjects}</metadata></package>"#).unwrap();
    zip.finish().unwrap();
}

#[test]
fn subjects_languages_and_collection_edits() {
    let tmp = tempfile::tempdir().unwrap();
    let books = tmp.path().join("books");
    write_tagged_epub(&books.join("a.epub"), "Alpha", "es", &["Science Fiction", "Space"]);
    write_tagged_epub(&books.join("b.epub"), "Beta", "es", &["Science Fiction"]);
    write_tagged_epub(&books.join("c.epub"), "Gamma", "en", &["History"]);
    let lib = Library::open(tmp.path().join("data")).unwrap();
    scan(&lib, &books);

    // Subjects with counts, alphabetical, with an optional prefix.
    let tags = lib.list_tags(None, 0, 10).unwrap();
    let names: Vec<(&str, u64)> = tags.items.iter().map(|t| (t.name.as_str(), t.book_count)).collect();
    assert_eq!(names, [("History", 1), ("Science Fiction", 2), ("Space", 1)]);
    assert_eq!(lib.list_tags(Some("sc"), 0, 10).unwrap().total, 1);
    // Anywhere in the name, any case, those starting with it first.
    assert_eq!(lib.list_tags(Some("FICTION"), 0, 10).unwrap().total, 1);
    let s: Vec<String> = lib.list_tags(Some("s"), 0, 10).unwrap().items.into_iter().map(|t| t.name).collect();
    assert_eq!(s, ["Science Fiction", "Space", "History"]);
    let sf = lib.list_books(&BookQuery { tag: Some("science fiction".into()), limit: 10, ..Default::default() }).unwrap();
    assert_eq!(sf.total, 2);

    // Languages with counts, and filtering by language.
    assert_eq!(lib.list_languages().unwrap(), vec![("es".to_string(), 2), ("en".to_string(), 1)]);
    let en = lib.list_books(&BookQuery { language: Some("EN".into()), limit: 10, ..Default::default() }).unwrap();
    assert_eq!((en.total, en.items[0].title.as_str()), (1, "Gamma"));

    // Collections can be renamed and deleted; books stay in the library.
    let shelf = lib.create_shelf("Sci-fi").unwrap();
    let other = lib.create_shelf("Others").unwrap();
    lib.add_to_shelf(shelf, sf.items[0].id).unwrap();
    lib.rename_shelf(shelf, "Science fiction").unwrap();
    assert!(lib.rename_shelf(shelf, "others").is_err(), "names are unique, ignoring case");
    assert!(lib.list_shelves().unwrap().iter().any(|s| s.name == "Science fiction" && s.book_count == 1));
    lib.delete_shelf(shelf).unwrap();
    let left: Vec<i64> = lib.list_shelves().unwrap().iter().map(|s| s.id).collect();
    assert_eq!(left, vec![other]);
    assert!(lib.book_shelves(sf.items[0].id).unwrap().is_empty());
    assert_eq!(lib.stats().unwrap().books, 3);
    assert!(matches!(lib.delete_shelf(shelf), Err(biblion_core::Error::NotFound(_))));
}

#[test]
fn remove_many_books_from_a_collection() {
    let tmp = tempfile::tempdir().unwrap();
    let books = tmp.path().join("books");
    for t in ["One", "Two", "Three"] {
        write_epub(&books.join(format!("{t}.epub")), t, "Some Author", 1);
    }
    let lib = Library::open(tmp.path().join("data")).unwrap();
    scan(&lib, &books);
    let ids: Vec<i64> = ["one", "two", "three"].iter().map(|t| find(&lib, t)[0].id).collect();
    let shelf = lib.create_shelf("Mine").unwrap();
    for id in &ids {
        lib.add_to_shelf(shelf, *id).unwrap();
    }

    assert_eq!(lib.remove_many_from_shelf(shelf, &ids[..2]).unwrap(), 2);
    let left = lib.list_books(&BookQuery { shelf_id: Some(shelf), limit: 10, ..Default::default() }).unwrap();
    assert_eq!(left.items.iter().map(|b| b.title.as_str()).collect::<Vec<_>>(), ["Three"]);
    // Books not in the collection are ignored; the library keeps all books.
    assert_eq!(lib.remove_many_from_shelf(shelf, &ids[..2]).unwrap(), 0);
    assert_eq!(lib.stats().unwrap().books, 3);
}

#[test]
fn highlights_notes_and_bookmarks() {
    use biblion_core::{AnnotationKind, AnnotationQuery, NewAnnotation};
    let tmp = tempfile::tempdir().unwrap();
    let books = tmp.path().join("books");
    write_epub(&books.join("a.epub"), "Alpha", "Ann Author", 1);
    write_epub(&books.join("b.epub"), "Beta", "Ben Author", 2);
    let lib = Library::open(tmp.path().join("data")).unwrap();
    scan(&lib, &books);
    let (a, b) = (find(&lib, "alpha")[0].id, find(&lib, "beta")[0].id);

    let new = |book, kind, locator: &str, text: &str, color: Option<&str>, percent| NewAnnotation {
        book_id: book,
        kind,
        locator: locator.into(),
        text: text.into(),
        note: None,
        color: color.map(Into::into),
        chapter: Some("Chapter 1".into()),
        percent,
    };
    let h1 = lib.add_annotation(&new(a, AnnotationKind::Highlight, "epubcfi(/6/4!/4/2,/1:0,/1:10)", "It was a dark night", Some("yellow"), 0.5)).unwrap();
    let h2 = lib.add_annotation(&new(a, AnnotationKind::Highlight, "epubcfi(/6/2!/4/2,/1:0,/1:5)", "First words", Some("blue"), 0.1)).unwrap();
    let bm = lib.add_annotation(&new(a, AnnotationKind::Bookmark, "epubcfi(/6/8!/4/2/1:0)", "Page start", None, 0.9)).unwrap();
    lib.add_annotation(&new(b, AnnotationKind::Highlight, "epubcfi(/6/2!/4/2,/1:0,/1:3)", "Beta quote", Some("yellow"), 0.3)).unwrap();

    // Per book, in reading order.
    let in_a: Vec<i64> = lib.book_annotations(a).unwrap().iter().map(|x| x.id).collect();
    assert_eq!(in_a, [h2, h1, bm]);

    // Notes can be added and changed; colour too.
    lib.update_annotation(h1, Some("Great opening"), Some("pink")).unwrap();
    let h = lib.book_annotations(a).unwrap().into_iter().find(|x| x.id == h1).unwrap();
    assert_eq!((h.note.as_deref(), h.color.as_deref()), (Some("Great opening"), Some("pink")));
    lib.update_annotation(h1, Some("  "), None).unwrap();
    let h = lib.book_annotations(a).unwrap().into_iter().find(|x| x.id == h1).unwrap();
    assert_eq!((h.note, h.color.as_deref()), (None, Some("pink")), "blank notes are removed, colour kept");

    // Library-wide listing with filters, newest first, with book details.
    let q = |q: AnnotationQuery| lib.list_annotations(&q).unwrap();
    let all = q(AnnotationQuery { limit: 10, ..Default::default() });
    assert_eq!(all.total, 4);
    assert_eq!(all.items[0].book_title, "Beta");
    let yellow = q(AnnotationQuery { color: Some("yellow".into()), limit: 10, ..Default::default() });
    assert_eq!(yellow.total, 1);
    let marks = q(AnnotationQuery { kind: Some(AnnotationKind::Bookmark), limit: 10, ..Default::default() });
    assert_eq!(marks.items.iter().map(|x| x.annotation.id).collect::<Vec<_>>(), [bm]);
    let found = q(AnnotationQuery { text: Some("dark".into()), limit: 10, ..Default::default() });
    assert_eq!(found.total, 1);
    let wildcard = q(AnnotationQuery { text: Some("%".into()), limit: 10, ..Default::default() });
    assert_eq!(wildcard.total, 0, "% and _ are matched literally");
    let of_b = q(AnnotationQuery { book_id: Some(b), limit: 10, ..Default::default() });
    assert_eq!(of_b.total, 1);
    assert_eq!(lib.annotation_counts().unwrap(), (3, 1), "highlights, bookmarks");

    lib.delete_annotation(h2).unwrap();
    assert!(matches!(lib.delete_annotation(h2), Err(biblion_core::Error::NotFound(_))));
    assert_eq!(lib.book_annotations(a).unwrap().len(), 2);
}

#[test]
fn dictionaries_install_define_and_remove() {
    let tmp = tempfile::tempdir().unwrap();
    // A tiny StarDict dictionary in a download folder.
    let src = tmp.path().join("download");
    std::fs::create_dir_all(&src).unwrap();
    let entries = [("faro", "Torre alta en las costas, con luz para guiar a los navegantes."), ("niebla", "Nube en contacto con la tierra.")];
    let (mut idx, mut data) = (Vec::new(), Vec::new());
    for (w, d) in entries {
        idx.extend_from_slice(w.as_bytes());
        idx.push(0);
        idx.extend_from_slice(&(data.len() as u32).to_be_bytes());
        idx.extend_from_slice(&(d.len() as u32).to_be_bytes());
        data.extend_from_slice(d.as_bytes());
    }
    std::fs::write(src.join("es.ifo"), "StarDict's dict ifo file\nversion=2.4.2\nbookname=Diccionario de prueba\nwordcount=2\nsametypesequence=m\n").unwrap();
    std::fs::write(src.join("es.idx"), &idx).unwrap();
    std::fs::write(src.join("es.dict"), &data).unwrap();

    let lib = Library::open(tmp.path().join("data")).unwrap();
    assert!(lib.list_dictionaries().is_empty());
    assert!(lib.define("faro").is_empty());

    let installed = lib.install_dictionary(&src.join("es.ifo")).unwrap();
    assert_eq!(installed.len(), 1);
    assert_eq!(installed[0].name, "Diccionario de prueba");
    let defs = lib.define("Faros.");
    assert_eq!(defs.len(), 1);
    assert!(defs[0].body.starts_with("Torre alta"));
    assert!(tmp.path().join("data/dictionaries").is_dir());

    assert!(lib.remove_dictionary(&installed[0].id).unwrap().is_empty());
    assert!(lib.define("faro").is_empty());
    assert!(src.join("es.ifo").exists(), "the original files are left alone");
}

#[test]
fn upgrading_recomputes_title_sort_keys() {
    let tmp = tempfile::tempdir().unwrap();
    let books = tmp.path().join("books");
    write_epub(&books.join("a.epub"), "Las (des)ventajas", "Some Author", 1);
    write_epub(&books.join("b.epub"), "Saga 11", "Some Author", 2);
    write_epub(&books.join("c.epub"), "Saga 5", "Some Author", 3);
    let data = tmp.path().join("data");
    {
        let lib = Library::open(&data).unwrap();
        scan(&lib, &books);
    }
    // Pretend the library was indexed by a version with the old keys (and
    // undo the later migrations, which run again).
    {
        let conn = rusqlite::Connection::open(data.join("library.db")).unwrap();
        conn.execute_batch("UPDATE books SET sort_title = 'zzz' || title; DROP TABLE reading_log; DROP INDEX progress_finished; ALTER TABLE progress DROP COLUMN finished_at; PRAGMA user_version = 3;").unwrap();
    }
    let lib = Library::open(&data).unwrap();
    let titles: Vec<String> = lib
        .list_books(&BookQuery { sort: SortBy::Title, limit: 10, ..Default::default() })
        .unwrap()
        .items
        .into_iter()
        .map(|b| b.title)
        .collect();
    assert_eq!(titles, ["Las (des)ventajas", "Saga 5", "Saga 11"]);
}

#[test]
fn authors_come_from_the_path_when_the_book_has_none() {
    let tmp = tempfile::tempdir().unwrap();
    let books = tmp.path().join("books");
    std::fs::create_dir_all(books.join("Frank_Caudett")).unwrap();
    std::fs::create_dir_all(books.join("_Otros")).unwrap();
    // Unreadable files (a half-downloaded book is mostly zeros).
    std::fs::write(books.join("Frank_Caudett/002_contra_Andromeda.epub"), vec![0u8; 4096]).unwrap();
    std::fs::write(books.join("_Otros/Habla_el_General-Agustin_Blanco_Munoz.epub"), vec![0u8; 4096]).unwrap();
    let data = tmp.path().join("data");
    let by_title = |lib: &Library| {
        let mut v: Vec<(String, String)> = lib
            .list_books(&BookQuery { sort: SortBy::Title, limit: 10, ..Default::default() })
            .unwrap()
            .items
            .into_iter()
            .map(|b| (b.title, b.authors.join("; ")))
            .collect();
        v.sort();
        v
    };
    let expected = [
        ("002 contra Andromeda".to_owned(), "Frank Caudett".to_owned()),
        ("Habla el General".to_owned(), "Agustin Blanco Munoz".to_owned()),
    ];
    {
        let lib = Library::open(&data).unwrap();
        scan(&lib, &books);
        assert_eq!(by_title(&lib), expected);
    }
    // A library indexed before this existed gets them when it is upgraded.
    {
        let conn = rusqlite::Connection::open(data.join("library.db")).unwrap();
        conn.execute_batch(
            "DELETE FROM book_authors; UPDATE books SET authors = '', author_sort = '',
             title = replace(replace(path, rtrim(path, replace(path, '/', '')), ''), '_', ' ');
             DROP TABLE reading_log; DROP INDEX progress_finished; ALTER TABLE progress DROP COLUMN finished_at;
             PRAGMA user_version = 4;",
        )
        .unwrap();
    }
    let lib = Library::open(&data).unwrap();
    assert_eq!(by_title(&lib), expected);
    let found = lib.list_books(&BookQuery { text: Some("caudett".into()), limit: 10, ..Default::default() }).unwrap();
    assert_eq!(found.items.len(), 1, "the author is searchable");
}

#[test]
fn health_finds_duplicates_unreadable_and_missing_books() {
    use biblion_core::health::{DuplicateKind, ProblemKind};
    let tmp = tempfile::tempdir().unwrap();
    let books = tmp.path().join("books");
    write_epub(&books.join("a/one.epub"), "Dune", "Frank Herbert", 1);
    std::fs::create_dir_all(books.join("b")).unwrap();
    std::fs::copy(books.join("a/one.epub"), books.join("b/copy.epub")).unwrap();
    write_epub(&books.join("c/other edition.epub"), "Dune", "Frank Herbert", 2);
    // Same size, same first and last 64 KiB, different middle: not a copy.
    let edge = |middle: u8| {
        let mut v = vec![7u8; 200 * 1024];
        v[100 * 1024] = middle;
        v
    };
    std::fs::write(books.join("edge1.pdf"), edge(1)).unwrap();
    std::fs::write(books.join("edge2.pdf"), edge(2)).unwrap();
    write_epub(&books.join("gone.epub"), "Gone", "Some One", 3);
    let data = tmp.path().join("data");
    let lib = Library::open(&data).unwrap();
    scan(&lib, &books);
    std::fs::remove_file(books.join("gone.epub")).unwrap();
    scan(&lib, &books);

    let identical = lib.duplicates(DuplicateKind::Identical).unwrap();
    assert_eq!(identical.len(), 1, "the edge-only match is not a copy: {identical:?}");
    assert_eq!(identical[0].books.len(), 2);
    assert!(identical[0].wasted > 0);

    let same = lib.duplicates(DuplicateKind::SameBook).unwrap();
    assert_eq!(same.len(), 1);
    assert_eq!(same[0].books.len(), 3);

    let counts = lib.health_counts().unwrap();
    assert_eq!((counts.unreadable, counts.missing), (2, 1));
    let unreadable = lib.problem_books(ProblemKind::Unreadable, 0, 10).unwrap();
    assert!(unreadable.items.iter().all(|b| b.error.is_some() && b.path.ends_with(".pdf")));
    let missing = lib.problem_books(ProblemKind::Missing, 0, 10).unwrap();
    assert_eq!(missing.items[0].title, "Gone");

    // Forgetting a book leaves its file alone.
    let copy = identical[0].books[1].clone();
    assert_eq!(lib.remove_books(&[copy.id, missing.items[0].id]).unwrap(), 2);
    assert!(std::path::Path::new(&copy.path).exists());
    assert!(lib.duplicates(DuplicateKind::Identical).unwrap().is_empty());
    assert_eq!(lib.health_counts().unwrap().missing, 0);
    assert!(lib.list_books(&BookQuery { text: Some("gone".into()), limit: 10, ..Default::default() }).unwrap().items.is_empty());
}

#[test]
fn reading_time_and_finished_books_are_counted() {
    let tmp = tempfile::tempdir().unwrap();
    let books = tmp.path().join("books");
    write_epub(&books.join("a.epub"), "Dune", "Frank Herbert", 1);
    write_epub(&books.join("b.epub"), "Emma", "Jane Austen", 2);
    let lib = Library::open(tmp.path().join("data")).unwrap();
    scan(&lib, &books);
    let ids: Vec<i64> = lib
        .list_books(&BookQuery { sort: SortBy::Title, limit: 10, ..Default::default() })
        .unwrap()
        .items
        .iter()
        .map(|b| b.id)
        .collect();
    let (dune, emma) = (ids[0], ids[1]);

    lib.log_reading(dune, "2026-11-10", 600, 12).unwrap();
    lib.log_reading(dune, "2026-11-10", 300, 5).unwrap();
    lib.log_reading(emma, "2026-11-11", 120, 2).unwrap();
    lib.log_reading(emma, "2025-12-31", 99_999, 1).unwrap(); // clamped, and outside the range
    assert!(lib.log_reading(emma, "11/11/2026", 10, 1).is_err());

    lib.set_progress(dune, "x", 1.0, true).unwrap();
    let s = lib.reading_stats("2026-01-01", "2026-12-31", 0, i64::MAX).unwrap();
    assert_eq!(s.days.len(), 2);
    assert_eq!((s.days[0].seconds, s.days[0].pages), (900, 17));
    assert_eq!(s.books_read, 2);
    assert_eq!(s.top_books[0].book.title, "Dune");
    assert_eq!(s.top_authors[0].name, "Frank Herbert");
    assert_eq!(s.finished.len(), 1);
    let first_finish = s.finished[0].finished_at;

    // Saving progress again keeps the date it was finished; un-finishing clears it.
    lib.set_progress(dune, "y", 1.0, true).unwrap();
    assert_eq!(lib.reading_stats("2026-01-01", "2026-12-31", 0, i64::MAX).unwrap().finished[0].finished_at, first_finish);
    lib.set_progress(dune, "y", 0.5, false).unwrap();
    assert!(lib.reading_stats("2026-01-01", "2026-12-31", 0, i64::MAX).unwrap().finished.is_empty());

    let old = lib.reading_stats("2025-01-01", "2025-12-31", 0, i64::MAX).unwrap();
    assert_eq!(old.days[0].seconds, 15 * 60);
}

#[test]
fn reading_time_can_be_put_right() {
    let tmp = tempfile::tempdir().unwrap();
    let books = tmp.path().join("books");
    write_epub(&books.join("a.epub"), "Dune", "Frank Herbert", 1);
    write_epub(&books.join("b.epub"), "Emma", "Jane Austen", 2);
    let lib = Library::open(tmp.path().join("data")).unwrap();
    scan(&lib, &books);
    let ids: Vec<i64> =
        lib.list_books(&BookQuery { sort: SortBy::Title, limit: 10, ..Default::default() }).unwrap().items.iter().map(|b| b.id).collect();
    let (dune, emma) = (ids[0], ids[1]);
    lib.log_reading(dune, "2026-11-10", 600, 12).unwrap();
    lib.log_reading(emma, "2026-11-10", 900, 3).unwrap();
    lib.log_reading(emma, "2026-11-12", 60, 1).unwrap();

    let all = lib.reading_entries("2026-11-01", "2026-11-30").unwrap();
    let seen: Vec<_> = all.iter().map(|e| (e.book.title.as_str(), e.day.as_str(), e.seconds)).collect();
    assert_eq!(seen, [("Emma", "2026-11-12", 60), ("Emma", "2026-11-10", 900), ("Dune", "2026-11-10", 600)]);

    // A book left open all night: the time is set, not added.
    lib.set_reading(emma, "2026-11-10", 1200, 3).unwrap();
    // Time read elsewhere can be added to a day with nothing.
    lib.set_reading(dune, "2026-11-11", 1800, 20).unwrap();
    // Nothing removes the day.
    lib.set_reading(emma, "2026-11-12", 0, 0).unwrap();
    assert!(lib.set_reading(emma, "12/11/2026", 10, 1).is_err());

    let s = lib.reading_stats("2026-11-01", "2026-11-30", 0, i64::MAX).unwrap();
    let days: Vec<_> = s.days.iter().map(|d| (d.day.as_str(), d.seconds, d.pages)).collect();
    assert_eq!(days, [("2026-11-10", 1800, 15), ("2026-11-11", 1800, 20)]);
}

#[test]
fn a_backup_restores_into_another_library() {
    use biblion_core::backup::{LibraryBackup, RestoreReport};
    use biblion_core::{AnnotationKind, NewAnnotation};
    let tmp = tempfile::tempdir().unwrap();
    let ids_by_title = |lib: &Library| -> Vec<i64> {
        lib.list_books(&BookQuery { sort: SortBy::Title, limit: 10, ..Default::default() }).unwrap().items.iter().map(|b| b.id).collect()
    };

    // The library the backup comes from.
    let books = tmp.path().join("books");
    write_epub(&books.join("a.epub"), "Dune", "Frank Herbert", 1);
    write_epub(&books.join("b.epub"), "Emma", "Jane Austen", 2);
    let old = Library::open(tmp.path().join("old")).unwrap();
    scan(&old, &books);
    let ids = ids_by_title(&old);
    old.set_progress(ids[0], "epubcfi(/6/4)", 0.4, false).unwrap();
    old.add_annotation(&NewAnnotation {
        book_id: ids[0],
        kind: AnnotationKind::Highlight,
        locator: "epubcfi(/6/4!/4/2,/1:0,/1:9)".into(),
        text: "The spice".into(),
        note: Some("Remember this".into()),
        color: Some("green".into()),
        chapter: None,
        percent: 0.4,
    })
    .unwrap();
    let shelf = old.create_shelf("Classics").unwrap();
    old.add_to_shelf(shelf, ids[1]).unwrap();
    old.set_favorite(ids[1], true).unwrap();
    old.log_reading(ids[0], "2026-11-10", 600, 30).unwrap();
    // Details edited by hand, and a cover picked online.
    let mut emma = old.get_book(ids[1]).unwrap().metadata;
    emma.series = Some("Austen Collection".into());
    emma.series_index = Some(4.0);
    old.update_metadata(ids[1], emma).unwrap();
    let cover = old.replace_cover(ids[0], &cover_jpeg(90)).unwrap();
    let json = serde_json::to_string(&old.export_backup().unwrap()).unwrap();

    // Another computer: the same files, somewhere else.
    let moved = tmp.path().join("moved");
    std::fs::create_dir_all(&moved).unwrap();
    std::fs::copy(books.join("a.epub"), moved.join("dune.epub")).unwrap();
    std::fs::copy(books.join("b.epub"), moved.join("emma.epub")).unwrap();
    let new = Library::open(tmp.path().join("new")).unwrap();
    scan(&new, &moved);
    let backup: LibraryBackup = serde_json::from_str(&json).unwrap();

    let preview = new.restore_backup(&backup, true).unwrap();
    assert_eq!((preview.books, preview.matched), (2, 2));
    assert_eq!((preview.progress, preview.annotations, preview.shelves_created, preview.shelf_books, preview.marks, preview.reading_days), (1, 1, 1, 1, 1, 1));
    assert_eq!(preview.edits, 2);
    // A preview changes nothing.
    assert!(new.export_backup().unwrap().books.is_empty());

    let done = new.restore_backup(&backup, false).unwrap();
    assert_eq!(done, preview);
    let ids = ids_by_title(&new);
    assert_eq!(new.book_annotations(ids[0]).unwrap()[0].note.as_deref(), Some("Remember this"));
    assert!(new.get_book(ids[1]).unwrap().favorite);
    assert!(new.list_shelves().unwrap().iter().any(|s| s.name == "Classics" && s.book_count == 1));
    assert_eq!(new.reading_stats("2026-01-01", "2026-12-31", 0, i64::MAX).unwrap().days[0].seconds, 600);
    let emma = new.get_book(ids[1]).unwrap();
    assert_eq!((emma.metadata.series.as_deref(), emma.metadata.series_index), (Some("Austen Collection"), Some(4.0)));
    assert_eq!(new.list_series(Some("collec"), 0, 10).unwrap().items, [("Austen Collection".to_string(), 1)]);
    assert_eq!(new.list_series(Some("tolstoy"), 0, 10).unwrap().total, 0);
    let dune = new.get_book(ids[0]).unwrap();
    // The picked cover comes back (from its thumbnail, so under a key of its own).
    let restored = dune.cover_key.unwrap();
    assert!(restored.starts_with(&format!("{}-", dune.fingerprint)) && restored != cover, "{restored}");
    assert!(new.thumbnail_path(&restored).is_file());

    // Restoring again adds nothing.
    let again = new.restore_backup(&backup, false).unwrap();
    assert_eq!(again, RestoreReport { books: 2, matched: 2, ..Default::default() });

    // Backups made before edits were kept still open.
    let mut old_style: serde_json::Value = serde_json::from_str(&json).unwrap();
    old_style.as_object_mut().unwrap().remove("edits");
    let backup: LibraryBackup = serde_json::from_value(old_style).unwrap();
    assert!(backup.edits.is_empty());
}

#[test]
fn a_chosen_cover_replaces_the_old_one_and_survives_rescans() {
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path().join("books");
    std::fs::create_dir_all(&root).unwrap();
    write_epub(&root.join("a.epub"), "Covered", "Some One", 3);
    let lib = Library::open(tmp.path().join("data")).unwrap();
    scan(&lib, &root);
    let id = find(&lib, "Covered")[0].id;
    let old = lib.get_book(id).unwrap().cover_key.unwrap();

    let key = lib.replace_cover(id, &cover_jpeg(77)).unwrap();
    assert_ne!(key, old, "a new key, so views drop the cached thumbnail");
    assert!(lib.thumbnail_path(&key).is_file());
    assert!(!lib.thumbnail_path(&old).exists(), "the unused old thumbnail is removed");

    // Touching the file makes the scanner read it again; the chosen cover stays.
    write_epub(&root.join("a.epub"), "Covered", "Some One", 4);
    lib.scan(&biblion_core::scanner::ScanOptions { roots: vec![root.clone()], force: true, ..Default::default() }, &|_| {}).unwrap();
    assert_eq!(lib.get_book(id).unwrap().cover_key.as_deref(), Some(key.as_str()));
    assert!(lib.replace_cover(9999, &cover_jpeg(1)).is_err());
}

fn write_cbz(path: &Path) {
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let mut zip = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
    zip.start_file("p1.jpg", SimpleFileOptions::default()).unwrap();
    zip.write_all(&cover_jpeg(5)).unwrap();
    zip.finish().unwrap();
}

#[test]
fn comics_are_named_from_their_files_and_folders() {
    let tmp = tempfile::tempdir().unwrap();
    let comics = tmp.path().join("Comics");
    let badlands = comics.join("Crossed/Badlands (Garth Ennis y Jacen Burrows)");
    write_cbz(&badlands.join("Crossed - Badlands 002 [TM][CRG].cbz"));
    write_cbz(&badlands.join("Crossed - Badlands 010 [TM][CRG].cbz"));
    write_cbz(&comics.join("Crossed/Crossed (Garth Ennis y Jacen Burrows)/Crossed Annual 2013.cbz"));
    let data = tmp.path().join("data");
    let check = |lib: &Library| {
        let issues = lib.list_books(&BookQuery { series: Some("Crossed - Badlands".into()), sort: SortBy::Series, limit: 10, ..Default::default() }).unwrap();
        let titles: Vec<_> = issues.items.iter().map(|b| (b.title.clone(), b.series_index)).collect();
        assert_eq!(titles, [("Crossed - Badlands 002".to_owned(), Some(2.0)), ("Crossed - Badlands 010".to_owned(), Some(10.0))]);
        assert_eq!(issues.items[0].authors, ["Garth Ennis", "Jacen Burrows"]);
        let annual = &find(lib, "annual")[0];
        assert_eq!(annual.series.as_deref(), Some("Crossed"));
        assert_eq!(lib.get_book(annual.id).unwrap().metadata.published.as_deref(), Some("2013"));
    };
    {
        let lib = Library::open(&data).unwrap();
        scan(&lib, &comics);
        check(&lib);
    }
    // Comics indexed the old way ("Crossed" as the author) are fixed on upgrade.
    {
        let conn = rusqlite::Connection::open(data.join("library.db")).unwrap();
        conn.execute_batch(
            "DELETE FROM book_authors;
             UPDATE books SET series = NULL, series_index = NULL, authors = 'Crossed', author_sort = 'crossed',
               title = 'Badlands 002 [TM][CRG]' WHERE title = 'Crossed - Badlands 002';
             UPDATE books SET series = NULL, series_index = NULL, authors = '', author_sort = '' WHERE series IS NOT NULL;
             PRAGMA user_version = 6;",
        )
        .unwrap();
    }
    let lib = Library::open(&data).unwrap();
    check(&lib);
}

#[test]
fn edited_details_are_written_into_comics() {
    let tmp = tempfile::tempdir().unwrap();
    let comics = tmp.path().join("Comics");
    write_cbz(&comics.join("Blame! 01.cbz"));
    // The same comic as a tar, which gets a copy.
    let mut tar = tar::Builder::new(std::fs::File::create(comics.join("Blame! 02.cbt")).unwrap());
    let page = cover_jpeg(9);
    let mut h = tar::Header::new_ustar();
    h.set_size(page.len() as u64);
    h.set_mode(0o644);
    h.set_cksum();
    tar.append_data(&mut h, "1.jpg", page.as_slice()).unwrap();
    tar.into_inner().unwrap();
    write_epub(&comics.join("a.epub"), "A Book", "Someone", 3);

    let lib = Library::open(tmp.path().join("data")).unwrap();
    scan(&lib, &comics);
    let mut ids: Vec<_> = find(&lib, "blame").iter().map(|b| b.id).collect();
    ids.sort();
    for &id in &ids {
        let mut m = lib.get_book(id).unwrap().metadata;
        m.description = Some("A city without end.".into());
        lib.update_metadata(id, m).unwrap();
    }
    ids.push(find(&lib, "A Book")[0].id);
    let plan = lib.embed_plan(&ids).unwrap();
    assert_eq!((plan.write, plan.copy, plan.skipped), (1, 1, 1));
    let go = std::sync::atomic::AtomicBool::new(false);
    for &id in &ids {
        lib.embed_details(id, false, &go).unwrap();
    }
    // The copy is there now, so it is not made again.
    let plan = lib.embed_plan(&ids).unwrap();
    assert_eq!((plan.write, plan.copy, plan.skipped), (1, 0, 2));

    let report = scan(&lib, &comics);
    assert_eq!((report.added, report.updated, report.missing, report.errors), (1, 1, 0, 0));
    assert_eq!(find(&lib, "blame").len(), 3);
    // Another library reads the details from the files alone.
    let fresh = Library::open(tmp.path().join("other")).unwrap();
    scan(&fresh, &comics);
    let told = find(&fresh, "blame").iter().filter(|b| fresh.get_book(b.id).unwrap().metadata.description.as_deref() == Some("A city without end.")).count();
    assert_eq!(told, 2);
}

#[test]
fn a_converted_comic_is_still_the_same_book() {
    let tmp = tempfile::tempdir().unwrap();
    let comics = tmp.path().join("Comics");
    std::fs::create_dir_all(&comics).unwrap();
    let original = comics.join("Blame! 01.cbt");
    let mut tar = tar::Builder::new(std::fs::File::create(&original).unwrap());
    for n in 1..=3u8 {
        let page = cover_jpeg(n);
        let mut h = tar::Header::new_ustar();
        h.set_size(page.len() as u64);
        h.set_mode(0o644);
        h.set_cksum();
        tar.append_data(&mut h, format!("{n}.jpg"), page.as_slice()).unwrap();
    }
    tar.into_inner().unwrap();

    let lib = Library::open(tmp.path().join("data")).unwrap();
    scan(&lib, &comics);
    let id = find(&lib, "blame")[0].id;
    lib.set_progress(id, "1", 0.5, false).unwrap();
    lib.set_favorite(id, true).unwrap();

    // Stopped: nothing is deleted and the book is as it was.
    let stop = std::sync::atomic::AtomicBool::new(true);
    assert!(lib.embed_details(id, true, &stop).is_err());
    assert!(original.exists() && lib.get_book(id).unwrap().path.ends_with(".cbt"));

    let go = std::sync::atomic::AtomicBool::new(false);
    let done = lib.embed_details(id, true, &go).unwrap().unwrap();
    assert!(done.copied && done.path.exists() && !original.exists());
    let report = scan(&lib, &comics);
    assert_eq!((report.added, report.updated, report.missing, report.unchanged), (0, 0, 0, 1));
    let book = lib.get_book(id).unwrap();
    assert_eq!((book.format, book.path.as_str()), (biblion_core::Format::Cbz, done.path.to_str().unwrap()));
    assert!(book.favorite && book.cover_key.is_some());
    assert_eq!(book.progress.unwrap().percent, 0.5);
    assert_eq!(lib.comic_pages(id).unwrap().len(), 3);
    assert_eq!(find(&lib, "blame").len(), 1);
}

#[test]
fn files_with_several_chapters_are_named_again() {
    let tmp = tempfile::tempdir().unwrap();
    let books = tmp.path().join("Leviathan");
    std::fs::create_dir_all(&books).unwrap();
    for name in ["Leviatán - 01-10.txt", "Leviatán - 11-20.txt", "Ana Paz - 1939-1945.txt"] {
        std::fs::write(books.join(name), name.repeat(4000)).unwrap();
    }
    let data = tmp.path().join("data");
    let lib = Library::open(&data).unwrap();
    scan(&lib, &books);
    assert_eq!(find(&lib, "leviatan").iter().filter(|b| b.series.as_deref() == Some("Leviatán")).count(), 2);
    let edited = find(&lib, "leviatan").iter().find(|b| b.series_index == Some(11.0)).unwrap().id;
    drop(lib);
    // As they were before: the range for a title, the series for an author.
    let db = data.join("library.db");
    let conn = rusqlite::Connection::open(&db).unwrap();
    conn.execute_batch(
        "UPDATE books SET title = substr(title, 10), authors = 'Leviatán', series = NULL, series_index = NULL WHERE series IS NOT NULL;
         PRAGMA user_version = 7;",
    )
    .unwrap();
    conn.execute("UPDATE books SET user_edited = 1 WHERE id = ?1", [edited]).unwrap();
    drop(conn);

    let lib = Library::open(&data).unwrap();
    let named = find(&lib, "leviatan").into_iter().find(|b| b.id != edited).unwrap();
    assert_eq!((named.title.as_str(), named.series.as_deref(), named.series_index, named.authors.len()), ("Leviatán 01-10", Some("Leviatán"), Some(1.0), 0));
    assert_eq!(lib.get_book(edited).unwrap().metadata.title.as_deref(), Some("11-20"), "edited by the user");
    assert_eq!(find(&lib, "Ana Paz")[0].title, "1939-1945");
}

#[test]
fn misspelled_searches_are_corrected_with_the_librarys_own_words() {
    let tmp = tempfile::tempdir().unwrap();
    let books = tmp.path().join("books");
    write_epub(&books.join("a.epub"), "Cien años de soledad", "Gabriel García Márquez", 1);
    write_epub(&books.join("b.epub"), "El coronel no tiene quien le escriba", "Gabriel García Márquez", 2);
    let lib = Library::open(tmp.path().join("data")).unwrap();
    scan(&lib, &books);

    assert!(find(&lib, "marqez").is_empty());
    let c = lib.correct_search("garcia marqez").unwrap().unwrap();
    assert_eq!((c.text.as_str(), c.total), ("garcia márquez", 2));
    assert_eq!(find(&lib, &c.text).len(), 2);
    assert_eq!(lib.correct_search("soledad").unwrap(), None);
    assert_eq!(lib.correct_search("\" OR * NEAR(").unwrap(), None);
    // Both words exist, but no book has the two: nothing better to offer.
    assert_eq!(lib.correct_search("soledda escriba").unwrap(), None);

    // New and edited books bring their words.
    assert_eq!(lib.correct_search("frankenstien").unwrap(), None);
    write_epub(&books.join("c.epub"), "Frankenstein", "Mary Shelley", 3);
    scan(&lib, &books);
    assert_eq!(lib.correct_search("frankenstien").unwrap().unwrap().text, "frankenstein");
    let id = find(&lib, "frankenstein")[0].id;
    let mut m = lib.get_book(id).unwrap().metadata;
    m.title = Some("Prometeo".into());
    lib.update_metadata(id, m).unwrap();
    assert_eq!(lib.correct_search("prometoe").unwrap().unwrap().text, "prometeo");
}

/// A second of silence per unit, tagged as a chapter of an album.
fn write_wav(path: &Path, seconds: u32, tags: &[(lofty::tag::ItemKey, &str)]) {
    use lofty::tag::{Tag, TagExt as _, TagType};
    std::fs::create_dir_all(path.parent().unwrap()).unwrap();
    let data = vec![0u8; (seconds * 8000) as usize * 2];
    let mut f = std::fs::File::create(path).unwrap();
    f.write_all(b"RIFF").unwrap();
    f.write_all(&(36 + data.len() as u32).to_le_bytes()).unwrap();
    f.write_all(b"WAVEfmt \x10\0\0\0\x01\0\x01\0").unwrap();
    f.write_all(&8000u32.to_le_bytes()).unwrap();
    f.write_all(&16000u32.to_le_bytes()).unwrap();
    f.write_all(b"\x02\0\x10\0data").unwrap();
    f.write_all(&(data.len() as u32).to_le_bytes()).unwrap();
    f.write_all(&data).unwrap();
    drop(f);
    if !tags.is_empty() {
        let mut tag = Tag::new(TagType::Id3v2);
        for (key, value) in tags {
            assert!(tag.insert_text(*key, (*value).to_owned()));
        }
        tag.save_to_path(path, lofty::config::WriteOptions::default()).unwrap();
    }
}

#[test]
fn audiobooks_are_folders_or_files_in_their_own_folders() {
    use lofty::tag::ItemKey::{AlbumTitle, TrackArtist, TrackTitle};
    let tmp = tempfile::tempdir().unwrap();
    let (books, audio) = (tmp.path().join("books"), tmp.path().join("audio"));
    let lib = Library::open(tmp.path().join("data")).unwrap();
    write_epub(&books.join("a.epub"), "Marianela", "Benito Pérez Galdós", 1);
    write_wav(&books.join("song.wav"), 1, &[]);
    for (file, seconds, title) in [("1.wav", 2, "Uno"), ("2.wav", 3, "Dos"), ("10.wav", 1, "Diez")] {
        write_wav(&audio.join("Theros").join(file), seconds, &[(AlbumTitle, "Marianela"), (TrackArtist, "Benito Pérez Galdós"), (TrackTitle, title)]);
    }
    std::fs::write(audio.join("Theros/cover.jpg"), cover_jpeg(9)).unwrap();
    std::fs::create_dir_all(audio.join("Rubén Darío")).unwrap();
    std::fs::copy(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/fixtures/chapters.m4b"), audio.join("Rubén Darío/Azul.m4b")).unwrap();

    let opts = ScanOptions { roots: vec![books.clone()], audio_roots: vec![audio.clone()], ..Default::default() };
    let r = lib.scan(&opts, &|_| {}).unwrap();
    assert_eq!((r.found, r.added, r.errors), (3, 3, 0), "music among the books is ignored: {r:?}");

    let listen = BookQuery { format: Some(biblion_core::Format::Audio), ..Default::default() };
    let page = lib.list_books(&listen).unwrap();
    assert_eq!(page.total, 2);
    let only = |media| lib.list_books(&BookQuery { media: Some(media), text: Some("marianela".into()), ..Default::default() }).unwrap();
    let (read, heard) = (only(biblion_core::Media::Books), only(biblion_core::Media::Audiobooks));
    assert_eq!((read.total, read.items[0].format), (1, biblion_core::Format::Epub));
    assert_eq!((heard.total, heard.items[0].format), (1, biblion_core::Format::Audio));
    let folder = page.items.iter().find(|b| b.title == "Marianela").unwrap();
    assert_eq!(folder.authors, ["Benito Pérez Galdós"]);
    assert!(folder.has_cover, "from cover.jpg");
    let a = lib.audio_book(folder.id).unwrap();
    assert_eq!(a.chapters.iter().map(|c| (c.title.as_str(), c.file)).collect::<Vec<_>>(), [("Uno", 0), ("Dos", 1), ("Diez", 2)]);
    assert!((a.seconds - 6.0).abs() < 0.1, "{a:?}");
    assert_eq!(lib.audio_files(folder.id).unwrap().len(), 3);

    let single = page.items.iter().find(|b| b.id != folder.id).unwrap();
    let a = lib.audio_book(single.id).unwrap();
    assert_eq!(a.files, 1);
    assert_eq!(a.chapters.iter().map(|c| (c.title.as_str(), c.start.round())).collect::<Vec<_>>(), [("El rey burgués", 0.0), ("La ninfa", 1.0), ("El fardo", 2.0)]);

    let epub = find(&lib, "marianela").into_iter().find(|b| b.id != folder.id).unwrap();
    assert!(lib.audio_book(epub.id).is_err(), "not an audiobook");
    assert!(lib.duplicates(biblion_core::health::DuplicateKind::SameBook).unwrap().is_empty(), "reading and listening are not duplicates");

    // Reading a folder again keeps it one book, with its progress.
    lib.set_progress(folder.id, "audio:3.5", 0.5, false).unwrap();
    let again = ScanOptions { audio_roots: vec![audio.join("Theros")], force: true, light: true, ..Default::default() };
    let r = lib.scan(&again, &|_| {}).unwrap();
    assert_eq!((r.found, r.added, r.updated, r.missing), (1, 0, 1, 0), "{r:?}");

    // A new chapter is a change; a renamed folder is the same book.
    write_wav(&audio.join("Theros/11.wav"), 1, &[]);
    assert_eq!(lib.scan(&opts, &|_| {}).unwrap().updated, 1);
    std::fs::rename(audio.join("Theros"), audio.join("Marianela")).unwrap();
    let r = lib.scan(&opts, &|_| {}).unwrap();
    assert_eq!((r.added, r.missing), (0, 0), "{r:?}");
    let book = lib.get_book(folder.id).unwrap();
    assert!(book.path.ends_with("Marianela"));
    assert_eq!(book.progress.unwrap().percent, 0.5);

    // Scanning only the books leaves the audiobooks alone.
    assert_eq!(scan(&lib, &books).missing, 0);
    std::fs::remove_dir_all(audio.join("Marianela")).unwrap();
    assert_eq!(lib.scan(&opts, &|_| {}).unwrap().missing, 1);
}

#[test]
fn every_kind_of_book_is_found_and_read() {
    use djvu_rs::djvu_encode::PageEncoder;
    let tmp = tempfile::tempdir().unwrap();
    let books = tmp.path().join("books");
    std::fs::create_dir_all(&books).unwrap();
    let put = |name: &str, bytes: &[u8]| std::fs::write(books.join(name), bytes).unwrap();

    let chapter = "Era una noche oscura y tormentosa, y nadie dormía en la casa del río.\n\n".repeat(60);
    put("Ana Paz - Tormenta.txt", format!("Capítulo 1\n\n{chapter}Capítulo 2\n\n{chapter}").as_bytes());
    put("README.txt", chapter.as_bytes());
    put("note.txt", b"buy milk");
    put("~$Draft.docx", b"lock");
    put("Brisa.rtf", br"{\rtf1\ansi{\info{\title Brisa}{\author Bruno Gil}}Hola, {\b mundo}.\par}");
    put("Broken.docx", b"not a zip");

    let mut page = djvu_rs::Bitmap::new(600, 800);
    for i in 100..500 {
        page.set_black(i, i);
    }
    put("Escaneado.djvu", &PageEncoder::from_bitmap(&page).encode().unwrap());

    let pages: Vec<Vec<u8>> = (1..=3).map(cover_jpeg).collect();
    let mut tar = tar::Builder::new(std::fs::File::create(books.join("Saga 01.cbt")).unwrap());
    let mut seven = sevenz_rust2::ArchiveWriter::create(books.join("Saga 02.cb7")).unwrap();
    for i in [2usize, 1, 0] {
        let name = format!("p{}.jpg", i + 1);
        let mut h = tar::Header::new_gnu();
        h.set_size(pages[i].len() as u64);
        h.set_mode(0o644);
        tar.append_data(&mut h, &name, pages[i].as_slice()).unwrap();
        seven.push_archive_entry(sevenz_rust2::ArchiveEntry::new_file(&name), Some(pages[i].as_slice())).unwrap();
    }
    tar.finish().unwrap();
    seven.finish().unwrap();

    let lib = Library::open(tmp.path().join("data")).unwrap();
    let r = scan(&lib, &books);
    assert_eq!((r.found, r.errors), (6, 1), "{:?}", r.error_samples);
    let get = |text: &str| lib.get_book(find(&lib, text)[0].id).unwrap();

    let txt = get("tormenta");
    assert_eq!(txt.metadata.authors, ["Ana Paz"]);
    assert_eq!(lib.analyze(txt.id).unwrap().chapters, 2);
    let epub = lib.converted(&txt).unwrap().unwrap();
    assert!(epub.starts_with(b"PK"));
    assert_eq!(epub, lib.converted(&txt).unwrap().unwrap(), "positions need the same book every time");

    assert_eq!(get("brisa").metadata.authors, ["Bruno Gil"]);
    assert!(lib.converted(&get("broken")).is_err());

    let djvu = get("escaneado");
    assert!(djvu.has_cover);
    assert_eq!((lib.comic_pages(djvu.id).unwrap().len(), djvu.metadata.page_count), (1, Some(1)));
    let img = image::load_from_memory(&lib.comic_page(djvu.id, 0).unwrap()).unwrap().to_luma8();
    assert_eq!(img.dimensions(), (600, 800));
    assert!(img.get_pixel(300, 300).0[0] < 100 && img.get_pixel(300, 100).0[0] > 200);
    assert!(lib.comic_page(djvu.id, 1).is_err());

    for name in ["saga 01", "saga 02"] {
        let comic = get(name);
        assert_eq!(comic.metadata.series.as_deref(), Some("Saga"));
        for (i, page) in pages.iter().enumerate() {
            assert_eq!(&lib.comic_page(comic.id, i).unwrap(), page, "{name} page {i}");
        }
    }
}

#[test]
fn many_books_at_once() {
    let books = tempfile::tempdir().unwrap();
    for i in 0..4 {
        write_epub(&books.path().join(format!("Book {i}.epub")), &format!("Book {i}"), "Some Author", 1);
    }
    let data = tempfile::tempdir().unwrap();
    let lib = Library::open(data.path()).unwrap();
    lib.scan(&ScanOptions { roots: vec![books.path().to_path_buf()], ..Default::default() }, &|_| {}).unwrap();
    let ids: Vec<i64> = lib.list_books(&BookQuery { limit: 10, ..Default::default() }).unwrap().items.iter().map(|b| b.id).collect();
    assert_eq!(ids.len(), 4);

    let shelf = lib.create_shelf("Holidays").unwrap();
    assert_eq!(lib.add_many_to_shelf(shelf, &ids[..3]).unwrap(), 3);
    // Those already in it are not counted again.
    assert_eq!(lib.add_many_to_shelf(shelf, &ids).unwrap(), 1);

    assert_eq!(lib.set_many_favorite(&ids[..2], true).unwrap(), 2);
    assert_eq!(lib.set_many_favorite(&ids[..3], true).unwrap(), 1);
    assert_eq!(lib.set_many_favorite(&ids, false).unwrap(), 3);

    // Finishing keeps the place of a book half read.
    lib.set_progress(ids[0], "here", 0.4, false).unwrap();
    assert_eq!(lib.set_many_finished(&ids[..2], true).unwrap(), 2);
    let p = lib.get_book(ids[0]).unwrap().progress.unwrap();
    assert!(p.finished && p.percent == 1.0 && p.locator == "here");
    assert_eq!(lib.set_many_finished(&ids[..2], true).unwrap(), 0);
    assert_eq!(lib.set_many_finished(&ids, false).unwrap(), 2);
    assert!(lib.get_book(ids[0]).unwrap().progress.is_none());

    // The same change in many: the rest of each stays, numbers go in order.
    let edit = biblion_core::BulkEdit { series: Some("Sea".into()), number_from: Some(3.0), add_tags: vec!["Travel".into()], ..Default::default() };
    let before = lib.get_book(ids[0]).unwrap().metadata;
    assert_eq!(lib.edit_many(&[ids[2], ids[0]], &edit).unwrap(), 2);
    let m = lib.get_book(ids[0]).unwrap().metadata;
    assert_eq!((m.series.as_deref(), m.series_index, m.tags), (Some("Sea"), Some(4.0), [before.tags.clone(), vec!["Travel".to_string()]].concat()));
    assert!(m.title.is_some());
    assert_eq!(lib.edit_many(&ids, &biblion_core::BulkEdit { series: Some(String::new()), remove_tags: vec!["travel".into()], ..Default::default() }).unwrap(), 2);
    let m = lib.get_book(ids[0]).unwrap().metadata;
    assert!(m.series.is_none() && m.series_index.is_none() && m.tags == before.tags);
}
