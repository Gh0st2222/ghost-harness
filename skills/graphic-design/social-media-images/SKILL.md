---
name: social-media-images
description: Make images for posts, stories, link previews, thumbnails and banners at the right size and crop. Use for Open Graph images, YouTube thumbnails or a set in several formats.
---

# Images for social media and link previews

## Sizes

As of December 2026. Platforms change these several times a year, so look at the platform's help page if the user needs exact values. ✓ means taken from the platform's own page, the rest from several agreeing guides.

| Use | Pixels | Note |
|---|---|---|
| Link preview (Open Graph) | 1200 × 630 | For all platforms. ✓ LinkedIn names 1200 × 627 |
| Instagram post | 1080 × 1350 (4:5) | The profile grid shows 3:4, about 1012 wide from the middle |
| Instagram post, tall | 1080 × 1440 (3:4) | Fills the grid tile exactly |
| Story, Reel, TikTok, Short | 1080 × 1920 (9:16) | Keep about 250 px free at the top and bottom, more where captions and buttons lie. Guides differ, so test in the app |
| YouTube thumbnail ✓ | 3840 × 2160, at least 640 wide | 16:9, up to 50 MB on the desktop. Design at 1280 × 720 |
| YouTube Shorts thumbnail ✓ | 2160 × 3840 | 9:16 |
| YouTube banner ✓ | 2560 × 1440 | Only about 1235 × 338 in the middle is visible everywhere |
| LinkedIn page cover ✓ | 1512 × 256 | PNG or JPEG up to 3 MB. Bottom right may be covered |
| LinkedIn page logo ✓ | 400 × 400 | |
| Square, fits everywhere | 1080 × 1080 | If only one version is possible |
| GitHub social preview | 1280 × 640 | Up to 1 MB |

PNG for text and areas, JPEG at quality 85 to 90 for photos. Platforms compress again, so avoid fine red text on dark, thin lines and noise. Export exactly at the target size, or at 2×, but no odd sizes.

## At the size of a stamp

On a phone a post is 7 cm wide, a thumbnail in a list 3 cm, a preview in a chat sometimes only 2. So:

- **One statement.** 3 to 7 words. The rest belongs in the caption.
- Text size: at 1080 width at least 40 px, headline 90 px and more. For thumbnails at 1280 width at least 90.
- High contrast in lightness between text and ground.
- Margin 6 to 8%, 80 px at 1080. Nothing important in the outer 10%, since everyone crops differently, and profile pictures are round.
- Small brand sign always in the same place. No big logo, as the name is above the post anyway.
- Bottom right on YouTube thumbnails stays free, for the duration.

The image and title work together. Don't repeat the title in the picture, but complete it.

## Link previews

```html
<meta property="og:title" content="How we cut build time to 40 seconds">
<meta property="og:description" content="Four changes, with measurements.">
<meta property="og:type" content="article">
<meta property="og:url" content="https://example.com/build-time">
<meta property="og:image" content="https://example.com/og/build-time.png">
<meta property="og:image:width" content="1200"><meta property="og:image:height" content="630">
<meta property="og:image:alt" content="Bar chart: build time falls from 210 to 40 seconds">
<meta name="twitter:card" content="summary_large_image">
```

- Address absolute, with `https`. PNG or JPEG, not SVG and safer without WebP. Under about 600 KB, or WhatsApp often shows nothing.
- Must be in the HTML from the server. Preview services don't run scripts.
- Reachable without signing in, not blocked by `robots.txt` or a bot defence.
- **Preview old or missing?** The platforms store it, sometimes for a week or longer. Give the picture a new file name, or fetch it again with the sharing debugger from Facebook or the Post Inspector from LinkedIn.
- Some chats crop to a square: the most important thing goes in the middle 630 pixels.

**One picture per page, generated:** with HTML in a headless browser at build time, or with Satori and resvg, which is behind `next/og`. Satori knows flexbox, grid and part of CSS, no selectors, and needs the font files. Of a variable font it takes only the default weight. Look at its README for the version you have, since support grows. Test with the longest title, and reduce the type in steps by length.

```js
const page = await browser.newPage({ viewport: { width: 1200, height: 630 }, deviceScaleFactor: 1 });
for (const post of posts) {
  await page.setContent(template(post));           // escape the title in the template
  await page.evaluate(() => document.fonts.ready);
  await page.screenshot({ path: `og/${post.slug}.png` });
}
```

## One idea, several formats

Don't scale and crop; place it anew. Keep picture, text and mark as separate parts, and use one HTML file with container queries or a variable per format. Start with the most difficult (usually 9:16 and the very wide banner). The elements stay, the arrangement changes: beside each other in the wide one, on top of each other in the tall one.

For photos set the focal point as a value (`object-position: 62% 30%`) per picture, and look at each crop. Faces cut at the forehead or chin are the most frequent accident.

## Carousels

First image: a promise or question that makes people swipe. Then one thought per image, 5 to 8 in all, all in the same size, since Instagram crops all to the format of the first. Something running over the edge shows that there's more. Last image: a summary worth saving, or one clear next step.

## Text and rights

- Copy names, numbers and quotes exactly from the user's material. Don't invent any figures or statements for impact.
- Alternative text for each image. Supply it with the file.
- Photos, music and logos need permission. "Found on the internet" isn't one.
- For adverts mark them as such where the law requires it. Mention it to the user.

## Check

1. Scale to 200 px width and look at it. Statement clear? Everything readable that's meant to be read?
2. Put the platform's covering areas over it as a half-transparent layer. Nothing important underneath.
3. Crop as a circle, as a square and at 3:4 from the middle.
4. Look at it on a dark and a light app background. White pictures lose their edge on white.
5. Pixel size, file size and format with a script, not by eye.
6. For link previews: `curl.exe -s https://example.com/page | Select-String 'og:'` shows the tags without scripts, and the picture's address returns 200 and `image/png`.
