# Orbit visual identity

![Eight-panel overview](../identity.png)

[Vertical showcase](Orbit-Long.jpg) · [PDF](Orbit-Identity.pdf) · [Individual panels](Carousel) · [App icon](Orbit-1024.png) · [Avatar](Avatar.png) · [X header](X-header.png) · [Repository preview](../social-preview.png)

## Mark

Orbit brings subscription renewals and quota resets into one view. A continuous O represents the cycle. Two opposing cuts mark the two events. The opening rises at 34 degrees and the silhouette has half-turn symmetry. The mark uses one ink color. Leave at least a quarter of its diameter clear on each side in standalone applications.

Use the [dark symbol](../../assets/brand/orbit.svg) or [light symbol](../../assets/brand/orbit-light.svg) on an uncluttered background. Keep the aspect ratio, negative space and orientation intact. The [wordmark](../../assets/brand/orbit-lockup.svg) uses Inter SemiBold with adjusted tracking. Product text uses Inter Regular, Medium and SemiBold.

## Color

Carbon and Chalk carry the identity. The dark interface pairs cool mint and blue to distinguish time windows. Amber and coral stand apart from the cool colors so that deadlines and destructive actions draw attention. Text labels preserve the meaning without color.

| Color | sRGB | Use |
| --- | --- | --- |
| Carbon | `#171717` | Mark on light backgrounds and app tile |
| Chalk | `#F4F3EF` | Reversed mark and primary text |
| Slate | `#15171A` | Grouped rows |
| Mint | `#77E2C7` | Primary actions, active state, short quota window |
| Periwinkle | `#A5BFFF` | Plans and weekly quota |
| Amber | `#FFC57B` | Upcoming renewals and low remaining capacity |
| Coral | `#FF938D` | Validation errors and removal |

## Production

The [Windows icon](../../assets/brand/orbit.ico) contains ten raster sizes from 16 through 256 px. At 24 px and below the mark occupies more of the tile. To rebuild the icon, tile and light symbol from the master SVG, make Sharp 0.34 available to Node and run `node scripts/brand.cjs` at the repository root. Cargo uses the checked-in files.

The eight 1080 × 1350 panels are numbered in reading order. For a two-part post, group 01–04 and 05–08. The cover uses an AI-generated material study. The symbol is a hand-drawn vector and application previews use synthetic data.
