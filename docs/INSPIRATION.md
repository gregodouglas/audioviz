# Inspiration and credits

audioviz is inspired by these visualizers and the people who made them. How the AI used them is in [`AI_DISCLOSURE.md`](../AI_DISCLOSURE.md).

## Sources

| Source | By | Licence | What we read |
|---|---|---|---|
| [Uberviz](https://uberviz.io) (Lantern, Pareidolia, BBNG, Word Problems, Splice, Loop) | [Felix Turner](https://airtight.cc) | none published | its pages, and the JavaScript and GLSL the site serves |
| [vizz.fm](https://vizz.fm) | [Mathew Preziotte](https://vizz.fm/about/) | none published | its pages, and its visuals playing |
| [audible-visuals](https://github.com/soniaboller/audible-visuals) | [Sonia Boller](https://github.com/soniaboller) | Apache-2.0 | its JavaScript |
| [2D distance functions](https://iquilezles.org/articles/distfunctions2d/) | [Inigo Quilez](https://iquilezles.org) | MIT | the article |

The moon jelly uses [Chris Wellons's lowbias32](https://github.com/skeeto/hash-prospector) (Unlicense) to seed the shader's tissue texture.

Uberviz's halftone and colorify passes are three.js examples by alteredq (MIT).

## In audioviz

| In audioviz | Inspired by |
|---|---|
| Crystal visual | Uberviz's Crystal |
| Spectrum wheel visual | Uberviz's Wheel |
| Loop visual | Uberviz's Loop |
| Eclipse visual | Uberviz's Eclipse |
| Ripples visual | Uberviz's Ripples |
| Halftone, Scanlines, Mirror, Glow, Vignette and Colorify effects | Uberviz's passes |
| Audio tunnel, Frequency hallway, Equalizer rings, Dot grid, Mesh grid, Textured sphere, Particle dance and Bug eyed visuals | vizz.fm's visuals of the same names |
| Waves' Solid and Glow (scene Wavy form) | vizz.fm's Wavy Form |
| Ribbons' Fall and Whirlpools paths | vizz.fm's Light Fall |
| Radial bars visual | vizz.fm's ring visuals, and the circular spectrum of music-channel videos |
| Spectrum bars visual | vizz.fm's bars, and the classic graphic equaliser |
| Spiral visual | audible-visuals' spirals |
| Spike sphere visual | audible-visuals' sphere |
| Spectrum lines visual | audible-visuals' lines |
| Polygon and Pulse visuals | Inigo Quilez's `sdRegularPolygon`, translated to WGSL and credited in the code |
| Waves visual | the *Unknown Pleasures* cover (Peter Saville, after a pulsar plot by Harold Craft) |
| Harmonograph visual | the Victorian harmonograph |
| Spectrogram visual | the classic scrolling spectrogram |

## Credit lines

A visual's `credit` field is shown in the app's panel. For a visual inspired by someone's work:

*Inspired by &lt;source's visual&gt; by &lt;author&gt; (&lt;url&gt;).*
