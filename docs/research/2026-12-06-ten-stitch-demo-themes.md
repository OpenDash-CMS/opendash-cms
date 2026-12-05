# OpenDash CMS — 10 Stitch Demo Themes Catalog & 46-Screen Manifest (2026-12-06)

- **Author:** Nova
- **Date:** 2026-12-06
- **Code Baseline:** `origin/main@c8083be7`
- **Scope:** 10 distinct Google Stitch projects, 10 formal Design Systems, and **46 full-length Desktop screens** (10 Home + 36 Inner — 100% header navigation coverage, `1440px` layout / `2560px` export width, `GEMINI_3_8_FLASH`) aligned with OpenDash CMS V1 capabilities.
- **Related Docs:** [`PRODUCT_REQUIREMENTS.md`](../product/PRODUCT_REQUIREMENTS.md) · [`CORE_FOUNDATION.md`](../contracts/CORE_FOUNDATION.md) · [`M5_THEME_TEMPLATES.md`](../contracts/M5_THEME_TEMPLATES.md) · [`2026-11-30-opendash-starter-stitch-analysis.md`](2026-11-30-opendash-starter-stitch-analysis.md) · [`2026-12-04-opendashcms-stitch-analysis.md`](2026-12-04-opendashcms-stitch-analysis.md) · [`opendash-stitch-to-theme/SKILL.md`](../../.agents/skills/opendash-stitch-to-theme/SKILL.md)
- **Artifact Hygiene:** Excludes local filesystem paths, credentials, and expiring signed Stitch asset URLs; records canonical Stitch project URLs, Design System Asset IDs, Screen IDs, and screenshot resource identifiers.

## 1. Master Inventory (10 Stitch Projects & Design Systems)

| # | Website & Niche | Style | Stitch Project Link & ID | Design System Name & Asset ID | Home Screen ID & Export Size | Screens | Status |
| :-: | :--- | :--- | :--- | :--- | :--- | :-: | :-: |
| 1 | **Kuro Studio** *(Creative / Digital Agency)* | Dark Neo-Editorial Bold | [OpenDash Demo 01 — Kuro Studio](https://stitch.google.com/projects/11982019684652416991) (`11982019684652416991`) | `Kuro Dark Neo-Editorial` (`assets/15548318594565423965`) | `1886a6d1cecd4215925cc46836c0f483` (`2560 × 9256`) | 5 | `COMPLETE` |
| 2 | **Kien Architects** *(Architecture & Interior)* | Scandinavian Soft Minimal | [OpenDash Demo 02 — Kien Architects](https://stitch.google.com/projects/6956924823896340367) (`6956924823896340367`) | `Kien Scandinavian Limestone` (`assets/6469049231901915966`) | `d609ce57cf514e2b9aa14165eea55bab` (`2560 × 11742`) | 5 | `COMPLETE` |
| 3 | **Ember & Hearth** *(Bistro & Roastery)* | Warm Vintage Craft | [OpenDash Demo 03 — Ember & Hearth](https://stitch.google.com/projects/1291716825367263950) (`1291716825367263950`) | `Ember Warm Vintage Craft` (`assets/10155298990445136876`) | `58900896ebfe4f1d81f9fbd2d00fad01` (`2560 × 7346`) | 4 | `COMPLETE` |
| 4 | **Suong Mai Retreat** *(Boutique Resort)* | Quiet Luxury Cinematic | [OpenDash Demo 04 — Suong Mai Retreat](https://stitch.google.com/projects/16289459773236965838) (`16289459773236965838`) | `Suong Mai Quiet Luxury` (`assets/17307980261585167332`) | `85ab70b35fa7432681329af49ad2a921` (`2560 × 13444`) | 4 | `COMPLETE` |
| 5 | **The Meridian** *(Online Magazine)* | Print Broadsheet | [OpenDash Demo 05 — The Meridian](https://stitch.google.com/projects/16289459773236967391) (`16289459773236967391`) | `Meridian Print Broadsheet` (`assets/16047221355274954743`) | `f01cb4c37e7e438285134816e6247dd2` (`2560 × 5456`) | 5 | `COMPLETE` |
| 6 | **Maison Living** *(Architectural Real Estate)* | Architectural Estate | [OpenDash Demo 06 — Maison Living](https://stitch.google.com/projects/5470401658833126256) (`5470401658833126256`) | `Maison Architectural Estate` (`assets/8863299406641642972`) | `1ce34140124b4a308e1ce96a02491b8b` (`2560 × 8228`) | 5 | `COMPLETE` |
| 7 | **Aura Dental** *(Dental & Wellness Clinic)* | Pastel Consumer Health | [OpenDash Demo 07 — Aura Dental](https://stitch.google.com/projects/4389192139440451050) (`4389192139440451050`) | `Aura Pastel Consumer Health` (`assets/2909565233828462504`) | `893f15ae452240ab9040db8f7bbdf12e` (`2560 × 6310`) | 5 | `COMPLETE` |
| 8 | **SHIFT Summit 2026** *(Design & AI Conference)* | Vibrant Swiss-Graphic Dark | [OpenDash Demo 08 — SHIFT Summit 2026](https://stitch.google.com/projects/12128186445854804228) (`12128186445854804228`) | `SHIFT Vibrant Swiss Dark` (`assets/12743982642277558417`) | `70274c3b82d143a8bccad94d838f249f` (`2560 × 9020`) | 4 | `COMPLETE` |
| 9 | **Moc & Da Objects** *(Furniture Showroom)* | Swiss Grid / Japandi | [OpenDash Demo 09 — Moc & Da Objects](https://stitch.google.com/projects/18243047151958050795) (`18243047151958050795`) | `Moc & Da Swiss Japandi` (`assets/13649790852828906657`) | `8653849d43424298a57798ffbf8ab735` (`2560 × 5824`) | 4 | `COMPLETE` |
| 10 | **Vanguard Legal** *(Corporate Law & Advisory)* | Editorial Authority Corporate | [OpenDash Demo 10 — Vanguard Legal](https://stitch.google.com/projects/7699819695484057375) (`7699819695484057375`) | `Vanguard Editorial Authority` (`assets/1012130442781991395`) | `d08c8b871033465394e808b7e1753a63` (`2560 × 7808`) | 5 | `COMPLETE` |

## 2. Design Tokens Matrix

| # | Website | Color Mode & Roundness | Palette (`Primary` / `Secondary` / `Tertiary` / `Neutral`) | Typography (`Headline` / `Body` / `Label`) |
| :-: | :--- | :--- | :--- | :--- |
| 1 | **Kuro Studio** | `DARK` · `ROUND_FOUR` | `#FF4D1C` / `#F5F3EE` / `#9A968E` / `#0B0C0E` | `Bricolage Grotesque` / `Inter` / `JetBrains Mono` |
| 2 | **Kien Architects** | `LIGHT` · `ROUND_FOUR` | `#2A2825` / `#8C7A6B` / `#5E6459` / `#F5F2EC` | `EB Garamond` / `Work Sans` / `Work Sans` |
| 3 | **Ember & Hearth** | `LIGHT` · `ROUND_EIGHT` | `#9E3B24` / `#24382E` / `#C48F45` / `#FAF4E8` | `Vollkorn` / `Be Vietnam Pro` / `Be Vietnam Pro` |
| 4 | **Suong Mai Retreat** | `LIGHT` · `ROUND_FOUR` | `#1D312C` / `#B59461` / `#5D7066` / `#F7F5F0` | `Playfair Display` / `Manrope` / `Manrope` |
| 5 | **The Meridian** | `LIGHT` · `ROUND_FOUR` | `#111111` / `#1D4ED8` / `#B91C1C` / `#FBFBF9` | `Newsreader` / `Source Sans 3` / `JetBrains Mono` |
| 6 | **Maison Living** | `LIGHT` · `ROUND_EIGHT` | `#163A34` / `#C68B59` / `#4B5E59` / `#FFFFFF` | `Source Serif 4` / `Plus Jakarta Sans` / `Plus Jakarta Sans` |
| 7 | **Aura Dental** | `LIGHT` · `ROUND_TWELVE` | `#0F766E` / `#F59E6C` / `#1E3A5F` / `#F4F9F7` | `Lexend` / `Inter` / `Lexend` |
| 8 | **SHIFT Summit 2026** | `DARK` · `ROUND_EIGHT` | `#C8FF3D` / `#FF3D8A` / `#6366F1` / `#0E0B1A` | `Barlow Condensed` / `Be Vietnam Pro` / `Space Mono` |
| 9 | **Moc & Da Objects** | `LIGHT` · `ROUND_FOUR` | `#3B2F2F` / `#B4532A` / `#7A7267` / `#F8F7F4` | `IBM Plex Sans` / `IBM Plex Serif` / `JetBrains Mono` |
| 10 | **Vanguard Legal** | `LIGHT` · `ROUND_FOUR` | `#0F1F38` / `#9A7B4F` / `#475569` / `#F9F8F5` | `Merriweather` / `IBM Plex Sans` / `IBM Plex Sans` |

## 3. Complete 46-Screen Inventory (10 Home + 36 Inner)

### 3.1 Home Screens (10)

| # | Slug | Website | Route Target | Screen ID | Export Size | Status |
| :-: | :--- | :--- | :--- | :--- | :--- | :-: |
| 1 | `01-kuro-home` | **Kuro Studio** | Home (`/`) | `1886a6d1cecd4215925cc46836c0f483` | `2560 × 9256` | `COMPLETE` |
| 2 | `02-kien-home` | **Kien Architects** | Home (`/`) | `d609ce57cf514e2b9aa14165eea55bab` | `2560 × 11742` | `COMPLETE` |
| 3 | `03-ember-home` | **Ember & Hearth** | Home (`/`) | `58900896ebfe4f1d81f9fbd2d00fad01` | `2560 × 7346` | `COMPLETE` |
| 4 | `04-suongmai-home` | **Suong Mai Retreat** | Home (`/`) | `85ab70b35fa7432681329af49ad2a921` | `2560 × 13444` | `COMPLETE` |
| 5 | `05-meridian-home` | **The Meridian** | Home (`/`) | `f01cb4c37e7e438285134816e6247dd2` | `2560 × 5456` | `COMPLETE` |
| 6 | `06-maison-home` | **Maison Living** | Home (`/`) | `1ce34140124b4a308e1ce96a02491b8b` | `2560 × 8228` | `COMPLETE` |
| 7 | `07-aura-home` | **Aura Dental** | Home (`/`) | `893f15ae452240ab9040db8f7bbdf12e` | `2560 × 6310` | `COMPLETE` |
| 8 | `08-shift-home` | **SHIFT Summit 2026** | Home (`/`) | `70274c3b82d143a8bccad94d838f249f` | `2560 × 9020` | `COMPLETE` |
| 9 | `09-mocda-home` | **Moc & Da Objects** | Home (`/`) | `8653849d43424298a57798ffbf8ab735` | `2560 × 5824` | `COMPLETE` |
| 10 | `10-vanguard-home` | **Vanguard Legal** | Home (`/`) | `d08c8b871033465394e808b7e1753a63` | `2560 × 7808` | `COMPLETE` |

### 3.2 Inner Screens (36 — 30 Core + 6 Supplemental)

| Slug | Website | Inner Page & Route | Screen ID | Export Size | Screenshot Resource Name | Status |
| :--- | :--- | :--- | :--- | :--- | :--- | :-: |
| `01-kuro-work` | **Kuro Studio** | Work Archive (`/work`) | `cbca5b3f4acd47acaf38c26578f71929` | `2560 × 6990` | `projects/11982019684652416991/files/0f30068032a94becbb078ed9e01d5dc6` | `COMPLETE` |
| `01-kuro-case-study` | **Kuro Studio** | Case Study Detail (`/work/solis-audio`) | `fc2ebbf253934a4abf2fbd78f94fd853` | `2560 × 7380` | `projects/11982019684652416991/files/b4fe4f3d5b784cf9a879f275e6c3047d` | `COMPLETE` |
| `01-kuro-studio` | **Kuro Studio** | Studio & Project Brief (`/studio`) | `3e9aaa7b3ae54880a66fd72c8234fc6b` | `2560 × 8094` | `projects/11982019684652416991/files/1e763475045c42098588c42284b3698a` | `COMPLETE` |
| `01-kuro-journal` | **Kuro Studio** | Journal Archive (`/journal`) | `3d12b24bddd5418ebb5abd6e114dc75f` | `2560 × 5046` | `projects/11982019684652416991/files/4fd925d603b9471cb2bb7d97a2b3b550` | `COMPLETE` |
| `02-kien-projects` | **Kien Architects** | Projects Archive (`/projects`) | `caa628cf425548709d3d09f3f01a7c63` | `2560 × 5262` | `projects/6956924823896340367/files/ef98395d49f441d382755db1487adbe1` | `COMPLETE` |
| `02-kien-project-detail` | **Kien Architects** | Project Detail (`/projects/courtyard-house-iv`) | `db448546ce9b4f77af1ab84acb484de6` | `2560 × 7706` | `projects/6956924823896340367/files/74722ffdd8bc4daebb1285a76f5bb158` | `COMPLETE` |
| `02-kien-practice` | **Kien Architects** | Practice & Materials (`/practice`) | `48d5cdbf776041b0b119eed2351bed17` | `2560 × 8462` | `projects/6956924823896340367/files/7f0e71e9e7454268ab6d66e1fc4d04` | `COMPLETE` |
| `02-kien-journal` | **Kien Architects** | Practice Journal (`/journal`) | `172a0acdd3b94f09bb9e500056988875` | `2560 × 6070` | `projects/6956924823896340367/files/603e60bc245941e39d6dd31fc4647d44` | `COMPLETE` |
| `03-ember-menu` | **Ember & Hearth** | Full HTML Menu (`/menu`) | `251095c913b640febc2ef10ad1ae0c05` | `2560 × 5376` | `projects/1291716825367263950/files/44da33db480e4ccc856babe92dc9de6a` | `COMPLETE` |
| `03-ember-story` | **Ember & Hearth** | Roastery & Our Story (`/story`) | `c638eb3a1e4842c1b88dd23bcc811dc0` | `2560 × 5948` | `projects/1291716825367263950/files/c32648271bfb464b9c8061aacebb861a` | `COMPLETE` |
| `03-ember-reserve` | **Ember & Hearth** | Locations & Reservations (`/reserve`) | `632c0207f7cc4a389a4e70821e1e98f0` | `2560 × 5402` | `projects/1291716825367263950/files/481573b16e4d433697100b5a16b57555` | `COMPLETE` |
| `04-suongmai-villas` | **Suong Mai Retreat** | Villas & Suites Archive (`/villas`) | `3ad1f0bea99441639e6e1e361a519567` | `2560 × 6008` | `projects/16289459773236965838/files/09548b63d9834fd38da50929ad1673ce` | `COMPLETE` |
| `04-suongmai-suite-detail` | **Suong Mai Retreat** | Suite Detail (`/villas/pine-ridge-pool-villa`) | `1a5ae34b65234f03af304ab60eb1cc55` | `2560 × 6554` | `projects/16289459773236965838/files/39dfb7514343468ca0ca98a674519110` | `COMPLETE` |
| `04-suongmai-experiences` | **Suong Mai Retreat** | Experiences & Stay Inquiry (`/experiences`) | `c7fd3de251894d61a375159f95b65aa0` | `2560 × 9564` | `projects/16289459773236965838/files/56eb2ed634484861b22aedb47f6c87ef` | `COMPLETE` |
| `05-meridian-archive` | **The Meridian** | Section Archive (`/category/systems`) | `9895a27f5aea45b6ad3de1c9d8404343` | `2560 × 6122` | `projects/16289459773236967391/files/1d72c3e588034a63a81258c935f51eaf` | `COMPLETE` |
| `05-meridian-article` | **The Meridian** | Long-Form Article (`/posts/local-first-craft-publishing`) | `ac1dbe92e3c14a319fff8df9a69ebaf9` | `2560 × 8604` | `projects/16289459773236967391/files/30282b89af914a61a849efbd1e1df88e` | `COMPLETE` |
| `05-meridian-search` | **The Meridian** | Site Search & Topics (`/?s=architecture`) | `4478bd78cbae443c97dc0e20068226e3` | `2560 × 4218` | `projects/16289459773236967391/files/d63b1971019943d39fa6fb6aa67ae57d` | `COMPLETE` |
| `05-meridian-about` | **The Meridian** | About, Masthead & Pitch Newsroom (`/about`) | `9b16340779724b46a79a649b9a1acd4f` | `2560 × 4724` | `projects/16289459773236967391/files/f2e48f09d4354a2d9682442542a0021d` | `COMPLETE` |
| `06-maison-properties` | **Maison Living** | Properties Directory (`/properties`) | `9388f12ac46141e0bffacf7f18f7f2ce` | `2560 × 5434` | `projects/5470401658833126256/files/a4e37592e7ed45a1a913541406dc680a` | `COMPLETE` |
| `06-maison-residence-detail` | **Maison Living** | Residence Detail & Floorplan (`/properties/the-veranda-house`) | `da191513a8e94ed2a4cc0134c93c421b` | `2560 × 6218` | `projects/5470401658833126256/files/c789e334b800473a940dbd07617a51fe` | `COMPLETE` |
| `06-maison-advisors` | **Maison Living** | Living Journal & Advisors (`/advisors`) | `5ae3ab8387b54148b68cd6380d9221c0` | `2560 × 5622` | `projects/5470401658833126256/files/fc9025fefa864073a7b421f1579baa98` | `COMPLETE` |
| `06-maison-journal-article` | **Maison Living** | Living Journal Article (`/journal/morning-light-along-the-saigon-river`) | `50e1cb86fb604c5d940325af647714a9` | `2560 × 7062` | `projects/5470401658833126256/files/743082a0dacc47c08e5b426964e218da` | `COMPLETE` |
| `07-aura-treatments` | **Aura Dental** | Treatments & Fees (`/treatments`) | `8f481edf33c245f9b073cb857492e4bc` | `2560 × 3122` | `projects/4389192139440451050/files/80d5d3e62b92407cbbddf97263832807` | `COMPLETE` |
| `07-aura-treatment-detail` | **Aura Dental** | Treatment Detail (`/treatments/routine-exam-and-clean`) | `e17b1f983e7c404989767f5d3b413158` | `2560 × 4318` | `projects/4389192139440451050/files/122e86972f72477aba8525d8864aab4d` | `COMPLETE` |
| `07-aura-locations` | **Aura Dental** | Doctors, Locations & Booking (`/locations`) | `6d121d1bab9e4c6eb49fad892f0f9643` | `2560 × 6218` | `projects/4389192139440451050/files/3897b1271b154aae97149cc3f25eb0ba` | `COMPLETE` |
| `07-aura-faq` | **Aura Dental** | Patient FAQ & First-Visit Guide (`/faq`) | `5cd8903ee4e640f19f1fdfa27ec4aca6` | `2560 × 5004` | `projects/4389192139440451050/files/6ec09ee951cf4f5bb3a18eaecfd8adcf` | `COMPLETE` |
| `08-shift-speakers` | **SHIFT Summit 2026** | Speakers Directory (`/speakers`) | `8cae8cb67af74b7aaa3d5d064eb82a2a` | `2560 × 4580` | `projects/12128186445854804228/files/20350b3c8a53497e88cdfcd7be1e91ae` | `COMPLETE` |
| `08-shift-schedule` | **SHIFT Summit 2026** | 2-Day Schedule & Session (`/schedule`) | `5fe1420656ef4bcc95671b2406ab2e43` | `2560 × 4464` | `projects/12128186445854804228/files/6dc737842a034493b9afc5db5732fb67` | `COMPLETE` |
| `08-shift-register` | **SHIFT Summit 2026** | Venue, FAQ & Pass Inquiry (`/register`) | `b250f89b2f5244528d138f08c05ca914` | `2560 × 5034` | `projects/12128186445854804228/files/64cb757405754a1796bb8021de3b6c08` | `COMPLETE` |
| `09-mocda-catalogue` | **Moc & Da Objects** | Full Object Catalogue (`/catalogue`) | `21474f922d15479cacc71c26742f0034` | `2560 × 4064` | `projects/18243047151958050795/files/04e017f6b8c34b119122a5d8c35ad14a` | `COMPLETE` |
| `09-mocda-spec` | **Moc & Da Objects** | Object Spec & Quote (`/catalogue/md-01-low-ash-lounge-chair`) | `e975da1948484bd0970eb5288ec74f36` | `2560 × 3968` | `projects/18243047151958050795/files/5222127b060942ff87293c5dbc659cd3` | `COMPLETE` |
| `09-mocda-showroom` | **Moc & Da Objects** | Materials & Private Showroom (`/showroom`) | `74069fcdef03458db27a461b41ddde7a` | `2560 × 5536` | `projects/18243047151958050795/files/3068370a50bc4f92af5e38d90e2c9bec` | `COMPLETE` |
| `10-vanguard-practices` | **Vanguard Legal** | Practice Areas (`/practices`) | `12a41c08abe14a90bb2ee5a3ef4cde2f` | `2560 × 3944` | `projects/7699819695484057375/files/cad198fc02174233b638ea2e088223f0` | `COMPLETE` |
| `10-vanguard-briefing` | **Vanguard Legal** | Legal Briefing Article (`/insights/vietnam-cross-border-data-framework-2026`) | `de76f1657b234aa28588244f8843d284` | `2560 × 5820` | `projects/7699819695484057375/files/d244a3f63cbd431aa611975b987c0baf` | `COMPLETE` |
| `10-vanguard-contact` | **Vanguard Legal** | Regional Offices & Confidential Inquiry (`/contact`) | `ea8b50cff14d408598d45141b893f14f` | `2560 × 4752` | `projects/7699819695484057375/files/8aaae2eb87a840868dc27c2f36e797ea` | `COMPLETE` |
| `10-vanguard-insights` | **Vanguard Legal** | Legal Insights & Briefings Archive (`/insights`) | `8a1cd6dbf49f4b6fae1a24b7110043c6` | `2560 × 5614` | `projects/7699819695484057375/files/805d837193994aea98c2940d992c3449` | `COMPLETE` |

## 4. OpenDash CMS V1 Architecture Mapping

| # | Website | Content Types & Taxonomies | Key Field Groups & Studio Core Blocks |
| :-: | :--- | :--- | :--- |
| 1 | **Kuro Studio** | `project` CPT (`work_category` taxonomy), `post` Journal | `client`, `year`, `services`, `gallery` ACF; `core/archive-loop`, `core/gallery`, `core/contact-form` project brief |
| 2 | **Kien Architects** | `project` CPT (`project_type` taxonomy), `post` Practice Journal | `location`, `area`, `year`, `materials`, `gallery` ACF; `core/gallery`, `core/accordion` studio process, `core/contact-form` |
| 3 | **Ember & Hearth** | `menu_item` CPT (`menu_section` taxonomy), `page` Story & Reserve | `price`, `dietary`, `origin` ACF; `core/tabs` menu categories, `core/contact-form` reservation inquiry |
| 4 | **Suong Mai Retreat** | `villa` CPT (`villa_tier` taxonomy), `experience` CPT or structured `page` | `occupancy`, `area`, `amenities`, `gallery` ACF; `core/slider`, `core/gallery`, `core/contact-form` stay inquiry |
| 5 | **The Meridian** | Core `post` + `category`/`tag` taxonomies, `page` About/Masthead | Reading Settings (`homepage_page_id` / `posts_page_id`), SQLite FTS5 `core/search-form` (`/?s=...`), `core/archive-loop` |
| 6 | **Maison Living** | `property` CPT (`district` / `property_type` taxonomies), `advisor` CPT or repeater, `post` Living Journal | `price`, `bedrooms`, `area`, `floorplan` ACF; `core/archive-loop`, `core/gallery`, `core/contact-form` |
| 7 | **Aura Dental** | `treatment` CPT (`treatment_category` taxonomy), `doctor` or `location` CPT/options, `page` FAQ | `duration`, `fee_range`, `steps` ACF; `core/accordion` patient FAQ, `core/contact-form` booking request |
| 8 | **SHIFT Summit 2026** | `speaker` CPT + `session` CPT (`day` / `track` taxonomies) | `time`, `stage`, `speaker` `entry_ref` ACF; `core/tabs` 2-day schedule, `core/accordion` FAQ, `core/contact-form` pass inquiry |
| 9 | **Moc & Da Objects** | `furniture_object` CPT (`object_category` / `material` taxonomies), `page` Showroom | `sku`, `dimensions`, `finish`, `lead_time` ACF; `core/gallery`, `core/tabs` material specs, `core/contact-form` quote request |
| 10 | **Vanguard Legal** | `practice_area` CPT + `post` Legal Insights (`insight_topic` taxonomy), `page` Regional Offices | `jurisdiction`, `author` ACF; `core/archive-loop`, `core/accordion`, `core/contact-form` confidential inquiry |

## 5. Responsive Breakpoint Contract & OpenDash V1 Guardrails

Because all 46 Stitch screens were generated at Desktop (`2560px` export), implementing any theme from this catalog uses the standard 3-tier responsive reflow contract (no separate mobile Stitch screens required):

| Breakpoint | Viewport Reference | Layout Behavior |
| :--- | :--- | :--- |
| **Desktop (`> 1120px`)** | Tested at `1440×900` | Full multi-column editorial grids, split heroes, sidebars, sticky panels, and horizontal desktop navigation menus. |
| **Tablet (`<= 1120px`)** | Tested at `1024×768` | 3-column and 4-column card/specification grids reflow cleanly to 2 columns; split forms/reader layouts stack secondary rails cleanly and compact navigation where width requires. |
| **Mobile (`<= 768px`)** | Tested at `390×844` & `320px` reflow | Single-column flow (`minmax(0, 1fr)`), zero horizontal document overflow (`documentElement.scrollWidth <= innerWidth`), `>= 44×44px` tap targets, accessible slide-over mobile drawer navigation (`Escape`, backdrop click, focus restoration), and `overflow-x: auto` wrappers for data tables. |

### OpenDash CMS V1 Guardrails

- **Zero Unsupported V1 Features:** No public customer login/account portals, no shopping cart or online checkout flows, and no fabricated metrics (no invented star ratings, review totals, client logo walls, or benchmark figures).
- **Theme Format V1 Compatibility:** Tokens map to Theme Format V1 `design_tokens` (`--od-*`) alongside self-hosted OFL `.woff2` webfont subsets (zero external CDN calls at runtime) and reusable Studio blocks (`core/slider`, `core/tabs`, `core/accordion`, `core/gallery`, `core/archive-loop`, `core/loop-item`, `core/contact-form`, `core/language-switcher`, `core/search-form`).
- **Footer Attribution:** All 10 demo footers carry `"Powered by OpenDash CMS"`.
- **Implementation Workflow:** Theme conversions follow [`opendash-stitch-to-theme`](../../.agents/skills/opendash-stitch-to-theme/SKILL.md) and [`opendash-theme-qa`](../../.agents/skills/opendash-theme-qa/SKILL.md), with deterministic demo blueprints (`SiteBlueprintV1`) so each theme boots cleanly as an isolated demo site.
