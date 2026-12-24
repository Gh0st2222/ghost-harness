---
name: slow-page-loads
description: Improve how fast a web page loads - LCP, layout shift, images, fonts, scripts, server time. Use for a slow site or poor Lighthouse score. For lag after loading use janky-interfaces.
---

# Slow page loads

## Measure like a visitor

Test the production build with a phone profile, because a developer's machine on a fast line shows nothing.

```powershell
npx lighthouse http://localhost:4173 --preset=desktop --view     # leave out --preset for a mid-range phone
```

Run it three times and take the median. Scores jump by 5 to 10 points on their own. For a public site look first at real visitors: PageSpeed Insights shows Chrome's field data of the last 28 days. Field data decides, Lighthouse explains.

Good values, at the 75th percentile of visits: LCP up to 2.5 s, CLS up to 0.1, INP up to 200 ms.

## Split the LCP

LCP is the moment the largest element appears. In the Performance panel of DevTools click the LCP mark. It shows the element and four parts. Fix the largest part, not the general list of tips.

| Part | Healthy share | If it's large |
|---|---|---|
| Time to first byte | 40% | Server, redirects, distance |
| Resource load delay | under 10% | The browser discovers the image or font too late |
| Resource load time | 40% | File too large, or slow host |
| Render delay | under 10% | CSS, JavaScript or a hidden element holds it back |

**First byte:** above about 800 ms look at redirects (`http` to `https` to `www`), slow queries, a cold start, and whether HTML could be cached at a CDN. With streaming the browser can start on CSS while the data is loading.

**Load delay:** the LCP image must be in the HTML as `<img src>`. It mustn't come from JavaScript, a CSS background or `loading="lazy"`. Give exactly this one image `fetchpriority="high"`. If it has to be a CSS background, preload it.

**Load time:** right size and format, see below.

**Render delay:** render-blocking CSS and scripts in the head, fonts that hide text, a fade-in that starts at `opacity: 0`, content that appears only after hydration, a consent or A/B script that hides the page.

## Images

```html
<img src="hero-1200.avif" srcset="hero-600.avif 600w, hero-1200.avif 1200w, hero-2000.avif 2000w"
     sizes="(min-width: 800px) 50vw, 100vw" width="1200" height="800" alt="..." fetchpriority="high">
```

- `sizes` must describe the real display width. If it's missing, the browser assumes the full window and loads the largest.
- AVIF works in all current browsers. WebP is the fallback for older ones, through `<picture>`. JPEG quality 75 to 80, AVIF about 50 to 60.
- `loading="lazy"` on everything below the first screen, and on nothing above it.
- `width` and `height` always, against jumps.
- A 300 kB animated GIF is a 30 kB video.

## Fonts

- Host them yourself as WOFF2, cut down to the scripts you need. Two or three files at most. A variable font replaces several weights.
- `font-display: swap`, plus a fallback with matching measures (`size-adjust`, `ascent-override`), or the text jumps when the font arrives. Next.js and `fontaine` calculate this.
- Preload only the one used in the first screen: `<link rel="preload" as="font" type="font/woff2" crossorigin href="...">`. Without `crossorigin` it's loaded twice.

## JavaScript

- Open the Coverage tab, or a bundle report (`rollup-plugin-visualizer`, `source-map-explorer`). Look for large single items: date libraries with all languages, an icon package imported as a whole, a chart library on a page without charts, polyfills, two versions of the same thing.
- Split by route, and load editors, maps and charts when they're needed: `const Chart = lazy(() => import("./Chart"))`. Reserve their space.
- Barrel files can prevent unused code from being dropped. Import directly from the file and compare the size.
- `<script defer>` or `type="module"`. A plain `<script src>` in the head stops everything.
- Other people's scripts (chat, analytics, tag managers) are often half of the total. Block them one at a time in the Network tab and measure. Bring the number to the user, since it's a business decision. Load a chat widget on the first click on a static button.

## Layout shift

Tick "Layout Shift Regions" in the Rendering tab, or look at the Performance panel, which names the elements. Causes: images without size, banners inserted at the top, late fonts, ads. Reserve space with `aspect-ratio` or `min-height`. Movement within 500 ms after a click doesn't count, but a slow answer that arrives later does.

## Network

- `Cache-Control: public, max-age=31536000, immutable` for files with a hash in the name.
- Brotli or Zstandard for text. Check the `content-encoding` header, especially for JSON and SVG.
- `<link rel="preconnect">` for at most two foreign hosts used right away. Preloading many things only takes bandwidth from the important one.
- Chains: HTML loads JS, which loads JSON, which names the image. Each step costs a round trip. Put data or a preload into the first HTML.
- For the next page: prefetch on hover, or speculation rules (Chrome and Edge, and Safari from 27.3).

## Check

Same page, same profile, median of three before and after, with LCP, CLS and transferred bytes: "LCP 4.1 s to 1.9 s, 2.3 MB to 610 kB". Look at the page while it loads, with "Slow 4G" and an empty cache: what do you see after one, two and three seconds? Then check that nothing got lost: sharp images on a high-density screen, correct fonts, working analytics. Field data follows after up to 28 days, so say that the improvement there can't be seen yet.
