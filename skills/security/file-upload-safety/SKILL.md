---
name: file-upload-safety
description: Accept files from users safely - type checks, size, names, storage, images, archives, serving them back. Use when adding or reviewing uploads, avatars, attachments or zip import.
---

# Accepting files

Two things make uploads dangerous: serving a file back so that it runs in someone's browser, and handing it to a program that reads it. Decide first which kinds you accept. A short list of allowed types, never a list of forbidden ones.

## In this order

1. **Permission and quota,** before reading the body.
2. **Size,** enforced while reading: at the proxy (`client_max_body_size` in nginx), in the framework, and by counting bytes in the stream. `Content-Length` can be missing or wrong. Also limit the number of files and the time.
3. **Content.** The `Content-Type` and extension come from the sender. Look at the first bytes with a library (`file-type` in Node, `puremagic` in Python, `infer` in Rust), compare with your list, and choose the extension yourself from the result.
4. **A name of your own:** `uuid + extension`. Keep the original name only as text in the database, cleaned of control characters and shortened, for display.
5. **Store it outside the web root,** ideally in object storage, private.
6. **Process** in a separate, limited step: re-encode, scan, extract.
7. **Release it** only when that's finished. Until then the state is "in progress".

```ts
const TYPES = { "image/jpeg": "jpg", "image/png": "png", "image/webp": "webp", "application/pdf": "pdf" } as const;

const head = await readFirstBytes(tmpPath, 4100);
const found = await fileTypeFromBuffer(head);
const ext = found && TYPES[found.mime as keyof typeof TYPES];
if (!ext) throw new HttpError(415, "Please upload a JPG, PNG, WebP or PDF.");
const key = `${accountId}/${crypto.randomUUID()}.${ext}`;
```

First bytes prove little: a file can be a valid GIF and valid JavaScript at once. That's why steps 4 to 6 and the headers below are needed as well.

## Images

Decode and write anew. That removes hidden content and, with it, the place where a photo was taken.

```ts
const out = await sharp(tmpPath, { limitInputPixels: 50_000_000, failOn: "error" })
  .rotate()                                   // apply the orientation before the metadata goes
  .resize({ width: 2048, height: 2048, fit: "inside", withoutEnlargement: true })
  .webp({ quality: 82 }).toBuffer();
```

- Limit pixels, not only bytes. A PNG of a few kilobytes can unpack to gigabytes. Pillow only warns above about 89 million pixels, and raises an error from twice that number. Set `Image.MAX_IMAGE_PIXELS` and turn the warning into an error.
- **SVG is a program**, with scripts and links. Refuse it, or convert it to PNG on the server. If it must stay SVG, clean it with DOMPurify and show it only through `<img>`, where scripts don't run.
- Don't pass uploads to ImageMagick or Ghostscript without a strict policy and isolation. Keep image libraries up to date.

## PDF, Office, HTML

- Show PDFs in the browser's own viewer from another domain, or offer them for download.
- Office files are ZIP archives with XML: the limits for archives apply, and the XML parser must not load external entities.
- Never show uploaded HTML on your domain.
- A virus scan (ClamAV, or the storage provider's) is useful if other people open the files. It finds known things only, so it replaces none of the other steps.

## Archives

Before unpacking, count entries and add up sizes. While unpacking, count the real bytes, since the sizes stated can be false. Stop at a limit, for example 1,000 files, 500 MB in total, and 100 times the packed size.

```python
base = Path(dest).resolve()
total = 0
with zipfile.ZipFile(src) as z:
    if len(z.infolist()) > 1000: raise Rejected("too many files")
    for info in z.infolist():
        target = (base / info.filename).resolve()
        if not target.is_relative_to(base): raise Rejected("path leaves the folder")
        if info.is_dir(): continue
        target.parent.mkdir(parents=True, exist_ok=True)
        with z.open(info) as i, open(target, "xb") as o:
            while chunk := i.read(65536):
                total += len(chunk)
                if total > 500_000_000: raise Rejected("too large")
                o.write(chunk)
```

`..` in names leads out of the folder, and so do absolute paths and links inside archives. For tar in Python use `extractall(dest, filter="data")`. Unpack into a new empty folder, don't unpack archives inside archives, and delete everything on failure. On Windows names such as `CON`, `a:b` and those with a trailing dot are special as well.

## Serving

```
Content-Type: image/webp            (from your list, never from the upload)
X-Content-Type-Options: nosniff
Content-Disposition: attachment; filename="file.pdf"; filename*=UTF-8''Rechnung%20M%C3%A4rz.pdf
Content-Security-Policy: sandbox; default-src 'none'
Cache-Control: private, max-age=300
```

- A separate domain (not just a subdomain of the main one, if cookies are set for the whole domain), so that a mistake doesn't reach the session.
- `inline` only for images, sound, video and perhaps PDF.
- Check permission on each access, or give out signed links with a short life. An unguessable address isn't enough for private documents, since links get passed on.

## Straight to object storage

For large files let the browser upload directly with a signed `POST` or `PUT`. Fix the key, type and maximum size in the signature (`content-length-range` works with `POST` policies only), and let it expire after minutes. The file isn't checked then. So upload into an "incoming" area, check it on the server, then move it. Delete leftovers by a rule after a day. Limit CORS to your own origin.

## Interface

State permitted types and size before choosing. `accept="image/png,image/jpeg"` is convenience, not a check. Show progress and allow cancelling. Name the reason and the file on failure. Keep the rest of the form.

## Check

Send these to the finished route, and look at what comes back and how it's served:

- an HTML file named `photo.jpg` with `Content-Type: image/jpeg`
- an SVG with `<script>`, a file named `../../x.png`, a name of 300 characters, `a.php.jpg`
- a PNG with 30,000 × 30,000 pixels, an empty file, a cut-off one
- a file one byte over the limit, and one without `Content-Length`
- an archive with a `../` entry and one that unpacks to ten times the limit
- the address of someone else's file, signed in as another user

Make these files yourself for the test. Then upload a phone photo, and confirm that it's upright and has no GPS data.
