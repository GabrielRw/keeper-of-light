# Memory extraction: qwen3.5-4b-q4_k_m/memories-v5

36 entries, 159 proposals, 0 errors, 23.6s per entry (max 48.9s).

| Measure | Result |
| --- | --- |
| Core memories found (recall) | 38/51 (75%) |
| … dev | 4/5 (80%) |
| … test | 34/46 (74%) |
| … fr | 14/21 (67%) |
| … en | 19/24 (79%) |
| … mixed | 5/6 (83%) |
| … long | 8/12 (67%) |
| Core memories found by an accurate statement (hand-graded) | 36/51 (71%) |
| Kept proposals: accurate (hand-graded) | 70/99 (71%) |
| Kept proposals: true but trivial | 18/99 (18%) |
| Kept proposals: wrong | 11/99 (11%) |
| Optional memories found | 15/35 (43%) |
| Dropped: quote not in the entry | 12/159 (8%) |
| Kept proposals grounded in a gold passage | 63/99 (64%) |
| Kind agrees with gold (grounded only) | 37/63 (59%) |
| Misattributed (trap fired) | 2/99 (2%) |
| Wrong language | 0/99 (0%) |
| First person or "the user" | 0/99 (0%) |
| Kept on entries with nothing to remember | 4 |

## The check

Proposals with a verbatim quote, then the yes/no check on each.

| Measure | Result |
| --- | --- |
| Rejected by the check | 48/147 (33%) |
| … wrong proposals rejected (caught) | 21/32 (66%) |
| … trivial proposals rejected | 13/31 (42%) |
| … accurate proposals rejected (lost) | 14/84 (17%) |

## Details

Hand grades: 🟢 accurate · ⚪ trivial · 🔴 wrong

✅ grounded in gold · ➕ not in gold (read it: extra or wrong) · 🕳️ missed core memory

### e001 (dev, fr, 391 chars, 32.0s)
- 🚫 check said no · 🟢 : `preference` Tient un journal tous les jours cette année. — «J'ai envie de tenir ce journal tous les jours cette année, au moins quelques lignes.»
- 🟢 · ✅ e001-2, e001-3: `value` Vise à arrêter de dire oui à tout au boulot. — «Objectifs flous : mieux dormir, reprendre la poterie, courir régulièrement, et arrêter de dire oui à tout au boulot.»
- 🟢 · ✅ e001-2, e001-3: `experience` A des objectifs flous pour mieux dormir et reprendre la poterie. — «Objectifs flous : mieux dormir, reprendre la poterie, courir régulièrement, et arrêter de dire oui à tout au boulot.»
- 🟢 · ✅ e001-2, e001-3: `experience` Vise à courir régulièrement. — «Objectifs flous : mieux dormir, reprendre la poterie, courir régulièrement, et arrêter de dire oui à tout au boulot.»
- 🚫 check said no · ⚪ : `experience` A une pistache qui boude et refuse de la regarder. — «Pistache boude depuis qu'on est revenus de Bretagne, elle dort sur le pull de Thomas et refuse de me regarder.»
- 🚫 check said no · 🔴 : `experience` A une pistache qui dort sur le pull de Thomas. — «Pistache boude depuis qu'on est revenus de Bretagne, elle dort sur le pull de Thomas et refuse de me regarder.»
- 🕳️ missed e001-1: Veut tenir ce journal tous les jours cette année.

### e002 (dev, en, 127 chars, 9.8s)
- 🚫 check said no · 🔴 : `preference` Grades essays on the kitchen table. — «Thomas is already grading his first batch of essays on the kitchen table, red pen and all.»
- ⚪ · ➕ unmatched: `experience` Feels the holidays are over. — «Can't believe the holidays are over.»

### e003 (dev, fr, 113 chars, 9.9s)
- 🚫 check said no · ⚪ : `experience` S'occupe d'un pistache. — «Pistache a encore fait tomber le basilic de l'étagère en me regardant droit dans les yeux.»
- ⚪ · ➕ unmatched: `preference` Prend du café et des tartines. — «Café, tartines, pluie.»

### e005 (dev, fr, 75 chars, 9.0s)
- 🟢 · ✅ e005-1: `experience` Se réveille à 4h10. — «Réveillée à 4h10.»
- 🔴 · ➕ unmatched: `preference` Note l'intérêt du plafond à cette heure-là. — «Le plafond est très intéressant à cette heure-là.»

### e010 (dev, fr, 213 chars, 15.5s)
- 🟢 · ✅ e010-1: `event` Raconte le message de la recruteuse à Thomas pendant le dîner. — «J'ai raconté le message de la recruteuse à Thomas pendant le dîner»
- ⚪ · ➕ unmatched: `event` Échange des rires avec Thomas sur les quenelles. — «il a rigolé : « Lyon ? Et tu ferais quoi, tu mangerais des quenelles tous les soirs ? »»
- 🚫 check said no · 🔴 : `preference` Choisit des sujets comme les pâtes au pesto, la série et le dodo. — «Pâtes au pesto, série, dodo.»

### e012 (test, mixed, 251 chars, 24.5s)
- ❌ dropped (this memory was not kept: its quote is not in the entry): `experience` S'ennuie parfois avec les collègues. — «Bastien, le nouveau lead design system, m'a expliqué pendant vingt minutes why every spacing must be a multiple de 4.»
- ⚪ · ➕ unmatched: `preference` Boit une bière tiède. — «Bref, j'ai bu une bière tiède et je suis rentrée.»
- 🟢 · ✅ e012-2: `value` Se sent compétente dans son métier. — «Genre, je sais, Bastien.»
- 🚫 check said no · 🔴 : `experience` Se sent fatiguée après une journée de travail. — «je suis rentrée.»
- ❌ dropped (this memory was not kept: its quote is not in the entry): `experience` Se sent frustrée par les règles des autres. — «m'a expliqué pendant vingt minutes why every spacing must be a multiple de 4.»
- 🚫 check said no · 🔴 : `preference` Préfère le calme à la discussion prolongée. — «Bref, j'ai bu une bière tiède et je suis rentrée.»
- 🕳️ missed e012-1: Est designer depuis huit ans.

### e016 (test, fr, 278 chars, 15.4s)
- 🟢 · ✅ e016-1: `preference` Courut 8 km en 46 minutes ce matin. — «Course ce matin aux Buttes-Chaumont : 8 km en 46 minutes, trois tours du parc plus l'aller-retour.»
- 🚫 check said no · 🔴 : `experience` S'est inscrite à une course de 10 km en octobre. — «Je veux m'inscrire à une course de 10 km en octobre, ça me ferait un objectif.»
- 🚫 check said no · 🔴 : `value` Vale l'effort physique. — «Les genoux ont tenu.»
- 🕳️ missed e016-2: Veut s'inscrire à une course de 10 km en octobre.

### e017 (test, en, 277 chars, 13.5s)
- 🟢 · ✅ e017-1: `preference` Values family connections by calling her brother Hugo. — «Called my brother Hugo tonight.»
- 🟢 · ➕ unmatched: `opinion` Thinks her brother's plan to open a bike repair shop is reasonable. — «He's been fixing bikes for friends in his garage forever, so it's not crazy.»
- 🚫 check said no · 🟢 : `value` Anticipates her mother's strong negative reaction to her brother's decision. — «Mum will freak out though.»

### e018 (test, en, 259 chars, 23.6s)
- 🟢 · ✅ e018-4: `preference` Learns Spanish on Duolingo for ten minutes daily. — «Ten minutes a day.»
- ❌ dropped (this memory was not kept: its quote is not in the entry): `preference` Plans to visit Mexico next spring. — «Thomas and I keep talking about going to Mexico next spring.»
- 🟢 · ✅ e018-3: `opinion` Believes the Duolingo app might be sufficient for her needs. — «Honestly I think this app might be all I need.»
- ⚪ · ➕ unmatched: `experience` Uses the little owl character as motivation. — «The little owl is weirdly motivating.»
- 🟢 · ➕ unmatched: `preference` Values practical language skills for travel. — «I want to be able to do more than point at menus.»
- ❌ dropped (this memory was not kept: its quote is not in the entry): `experience` Discusses travel plans with Thomas. — «Thomas and I keep talking about going to Mexico next spring.»
- 🕳️ missed e018-1: Started learning Spanish on Duolingo.
- 🕳️ missed e018-2: Talks with Thomas about going to Mexico next spring.

### e021 (test, fr, 1718 chars, 42.7s)
- ❌ dropped (this memory was not kept: its quote is not in the entry): `event` A assisté à une réunion d'entreprise où une coupe budgétaire de 20 % a été annoncée. — «Coupure budgétaire de 20 % sur l'ensemble des équipes produit et marketing.»
- 🚫 check said no · 🔴 : `opinion` A trouvé la réaction du CEO sur l'opportunité de se concentrer sur l'essentiel énervante. — «Bastien a dit très fort que c'était « une opportunité pour se concentrer sur l'essentiel », ce qui m'a un peu énervée.»
- 🚫 check said no · 🔴 : `preference` Aime garder les informations négatives sur les autres pour elle-même. — «Mais elle m'a dit, en me demandant de garder ça pour moi, que le contrat de Noé, notre designer junior en CDD, ne sera pas renouvelé en décembre.»
- 🟢 · ✅ e021-3: `value` Déteste la position de savoir que quelqu'un d'autre va perdre son emploi sans le savoir. — «Je vais devoir le regarder dans les yeux tous les jours en sachant ça. Je déteste cette position.»
- 🟢 · ➕ unmatched: `experience` A eu le cœur qui battait fort lors d'une demande de passage dans une petite salle. — «J'ai cru que c'était pour moi, j'avais le cœur qui tapait.»
- 🟢 · ➕ unmatched: `story` A perdu deux collègues, un illustrateur et une rédactrice UX, suite à la décision de l'entreprise. — «Tous les contrats freelance arrêtés à la fin du mois, ce qui veut dire qu'on perd Antoine, l'illustrateur, et la rédactrice UX qui bossait avec nous depuis deux ans.»
- 🕳️ missed e021-1: Son entreprise coupe 20 % du budget produit et marketing et gèle les embauches.
- 🕳️ missed e021-2: Son poste n'est pas menacé, d'après Sophie.

### e023 (test, en, 274 chars, 13.8s)
- 🚫 check said no · 🔴 : `experience` Rejected a new button variant by a colleague. — «Bastien rejected my new button variant for the Boussole onboarding because it 'doesn't exist in the library'.»
- 🚫 check said no · 🟢 : `opinion` Finds a colleague too rigid. — «He's so rigid. Rules for the sake of rules.»
- 🔴 · ✅ e023-1: `decision` Does not plan to enjoy working with a colleague. — «I don't think I'm going to enjoy working with him.»

### e026 (test, mixed, 129 chars, 16.1s)
- ⚪ · ➕ unmatched: `preference` Mange sa salade en silence. — «J'ai mangé ma salade en silence.»
- 🚫 check said no · ⚪ : `experience` Écoute les rumeurs sur les licenciements pendant le déjeuner. — «everyone's talking about the cuts. Rumeurs partout, nobody knows anything.»
- 🚫 check said no · ⚪ : `opinion` Sens que les rumeurs sont vaines car personne ne sait rien. — «Rumeurs partout, nobody knows anything.»
- ⚪ · ➕ unmatched: `experience` Participe à un déjeuner avec l'équipe. — «Lunch avec l'équipe»

### e040 (test, en, 137 chars, 12.2s)
- 🟢 · ✅ e040-1: `preference` Drinks matcha latte at a small café. — «Afternoon matcha latte at Kissa, the tiny café downstairs from the office.»
- 🟢 · ✅ e040-1: `preference` Likes the ten minutes spent at the café. — «My favourite ten minutes of the day.»
- 🟢 · ➕ unmatched: `preference` Prefers matcha latte over coffee. — «At least it's not coffee.»

### e041 (test, fr, 304 chars, 27.4s)
- 🟢 · ✅ e041-1: `experience` Se réveille entre 4h et 4h30 chaque nuit. — «Je me réveille toujours entre 4h et 4h30, et impossible de me rendormir.»
- 🟢 · ✅ e041-3: `preference` Place le téléphone dans la cuisine pour améliorer son sommeil. — «On a mis le téléphone dans la cuisine ce soir.»
- 🟢 · ✅ e041-2: `opinion` Attribue ses troubles du sommeil au stress de son travail. — «Je pense que c'est le stress du boulot.»
- 🟢 · ➕ unmatched: `experience` Lit des conseils sur l'hygiène du sommeil. — «J'ai lu des trucs sur l'hygiène du sommeil : pas d'écran une heure avant, chambre à 18°, pas d'alcool.»
- 🚫 check said no · 🔴 : `experience` Vive dans un environnement où elle tente de respecter une température de 18°. — «chambre à 18°»
- 🟢 · ✅ e041-4: `experience` Souligne que ses nuits s'aggravent progressivement. — «Les nuits sont de pire en pire.»

### e044 (test, en, 267 chars, 22.0s)
- 🚫 check said no · 🔴 : `preference` Values showing up on Duolingo over actual language acquisition. — «It rewards me for showing up, not for learning.»
- 🚫 check said no · 🟢 : `experience` Managed to say only one sentence in Spanish. — «I tried to tell Thomas what I did today in Spanish and only managed 'yo como una manzana'.»
- 🟢 · ✅ e044-1: `opinion` Thinks the app is a game rather than a teacher. — «I'm starting to think this app is a game, not a teacher.»
- 🟢 · ✅ e044-2: `experience` Has maintained a twelve-day streak on Duolingo. — «Duolingo streak: 12 days.»
- ⚪ · ➕ unmatched: `experience` Attempted to speak Spanish to a person named Thomas. — «I tried to tell Thomas what I did today in Spanish»

### e054 (test, en, 404 chars, 27.4s)
- 🔴 · ✅ e054-1: `preference` Hates the idea that moving jobs costs more than staying put. — «That's true and I hate it.»
- 🟢 · ✅ e054-1: `experience` Had a long talk with Thomas about Lyon tonight. — «Long talk with Thomas about Lyon tonight, the real one.»
- 🚫 check said no · ⚪ : `opinion` Thinks moving isn't just quitting for a teacher. — «He explained that for a teacher, moving isn't just quitting»
- ⚪ · ➕ unmatched · ⚠️ misattributed? (Thomas is the teacher who would need a transfer): `reasoning` Understands that a teacher needs a mutation to move to the Lyon académie. — «He explained that for a teacher, moving isn't just quitting: he'd have to ask for a 'mutation' to the Lyon académie»
- 🚫 check said no · ⚪ : `experience` Observed that Thomas was calmer than last week. — «He was calmer than last week.»
- 🚫 check said no · 🟢 : `opinion` Believes Thomas is right about the high cost of moving. — «He said 'I'm not saying no, I'm saying it costs me more than it costs you.'»

### e062 (test, fr, 449 chars, 31.3s)
- 🟢 · ✅ e062-1: `experience` Fait une randonnée en forêt de Fontainebleau avec Thomas. — «Grande randonnée en forêt de Fontainebleau avec Thomas : 14 km autour des gorges d'Apremont.»
- 🚫 check said no · 🔴 : `preference` Préfère marcher plutôt que de courir. — «On a marché, pas couru (Thomas dit que la course c'est « mon truc à moi »).»
- 🟢 · ✅ e062-3: `value` Vale le silence et l'absence de discussion sur Lyon. — «On n'a pas parlé de Lyon une seule fois. C'était volontaire et c'était bien.»
- ⚪ · ➕ unmatched: `experience` Profite de pique-niques simples avec des sandwichs comté-cornichons et du thé. — «On a pique-niqué sur un gros rocher plat : sandwichs comté-cornichons, pommes, thermos de thé.»
- ❌ dropped (this memory was not kept: its quote is not in the entry): `experience` Note l'odeur de champignons et de feuilles mouillées dans la forêt. — «Une odeur de champignons et de feuilles mouillées.»
- ❌ dropped (this memory was not kept: its quote is not in the entry): `experience` Contemple des rochers et des grimpeurs avec leurs crash pads. — «Des rochers partout, des grimpeurs avec leurs crash pads.»

### e069 (test, mixed, 384 chars, 28.3s)
- 🟢 · ✅ e069-1: `experience` Pratique l'espagnol avec un tandem à Oberkampf. — «Premier tandem d'espagnol tonight with Mateo, un mec de Valence qui veut améliorer son français.»
- 🟢 · ✅ e069-2: `preference` Préfère l'apprentissage par tandem aux applications comme Duolingo. — «This is SO much better than the app.»
- 🟢 · ✅ e069-1: `experience` Planifie de recommencer la semaine prochaine. — «On recommence la semaine prochaine.»
- 🟢 · ➕ unmatched: `experience` Corrige gentiment les erreurs de son partenaire. — «He corrected me gently, I corrected his « je suis excité » (lol).»
- 🟢 · ✅ e069-2: `experience` Parle plus en espagnol en une heure qu'en trois semaines de Duolingo. — «J'ai plus parlé en une heure qu'en trois semaines de Duolingo.»
- ⚪ · ➕ unmatched: `experience` Se retrouve dans un café à Oberkampf pour apprendre. — «On s'est retrouvés dans un café à Oberkampf : 45 min en espagnol, 45 min en français.»

### e071 (test, en, 186 chars, 5.9s)
- 🔴 · ✅ e071-1: `preference` Likes when teachers love their job. — «I love when he loves his job.»

### e075 (test, fr, 553 chars, 31.6s)
- 🟢 · ✅ e075-4: `preference` Préfère un poste de lead avec une équipe et une boîte qui investit. — «un vrai poste de lead avec une équipe ; une boîte qui investit au lieu de couper»
- ❌ dropped (this memory was not kept: its quote is not in the entry): `preference` Désire des loyers plus bas et la Croix-Rousse à Lyon. — «des loyers plus bas (en théorie) ; la Croix-Rousse.»
- 🚫 check said no · 🔴 : `value` Évalue positivement la présence de Léa, de Marseille et d'Hugo. — «Léa part de toute façon ; Marseille et Hugo à 1h40 de train»
- 🚫 check said no · 🟢 : `value` Désire l'atelier de poterie et Mireille. — «l'atelier de poterie et Mireille»
- 🚫 check said no · 🟢 : `value` Valeur son parcours de course. — «mon parcours de course»
- 🟢 · ✅ e075-1: `interpretation` Peut fuir le boulot plutôt que d'aller vers quelque chose. — «partir peut-être pour fuir le boulot plutôt que pour aller vers quelque chose.»
- 🕳️ missed e075-2: A 34 ans.

### e080 (test, fr, 137 chars, 20.0s)
- 🔴 · ➕ unmatched: `event` Participe à une réunion parents-professeurs qui se termine sur un conflit. — «une réunion parents-profs qui a dégénéré.»
- 🔴 · ➕ unmatched · ⚠️ misattributed? (Thomas came home exhausted from his school): `experience` Se sent épuisé après avoir quitté l'école. — «Thomas rentre épuisé du lycée de Montreuil»
- 🚫 check said no · ⚪ : `preference` Consomme des œufs au plat. — «On a mangé des œufs au plat»
- 🚫 check said no · ⚪ : `opinion` Évalue une série comme nulle. — «devant une série nulle»

### e090 (test, en, 366 chars, 21.9s)
- 🚫 check said no · 🟢 : `preference` Values that her partner does not sacrifice anything. — «I said I didn't want him to sacrifice anything.»
- 🟢 · ➕ unmatched: `event` Had a heavy talk with Thomas about moving to Lyon. — «Heavy talk with Thomas tonight.»
- 🚫 check said no · 🔴 : `opinion` Thinks that couples sometimes sacrifice things. — «He said 'that's what couples do sometimes'.»
- ⚪ · ➕ unmatched: `experience` Went to bed without deciding anything. — «We went to bed without deciding anything.»
- 🟢 · ✅ e090-3: `interpretation` Keeps thinking about the face Thomas made. — «I keep thinking about the face he made.»
- 🕳️ missed e090-1: Doesn't want Thomas to sacrifice anything for Lyon.

### e096 (test, fr, 55 chars, 10.1s)
- 🚫 check said no · ⚪ : `experience` S'ennuie dans le métro. — «Pluie, pluie, pluie.»
- 🚫 check said no · ⚪ : `experience` Se sent mal à l'aise sur le sol du métro. — «Le sol du métro est une patinoire.»

### e101 (test, fr, 399 chars, 32.7s)
- 🟢 · ✅ e101-1: `event` Félicite Thomas à son anniversaire en lui offrant des mugs qu'elle a fabriqués. — «Je lui ai offert les deux mugs bleus de l'atelier.»
- ⚪ · ➕ unmatched: `experience` Dîne avec Thomas au restaurant géorgien de la rue de la Fontaine-au-Roi. — «Dîner au restaurant géorgien de la rue de la Fontaine-au-Roi : khatchapouri, khinkalis, un vin orange très bizarre.»
- 🚫 check said no · ⚪ : `opinion` Écoute Thomas lorsqu'il lui dit que cette année était belle. — «Il m'a dit « quelle que soit ta décision, cette année était belle ».»
- 🚫 check said no · 🔴 : `preference` Choisit des mugs bleus pour l'atelier. — «Je lui ai offert les deux mugs bleus de l'atelier.»
- ❌ dropped (this memory was not kept: its quote is not in the entry): `interpretation` Rit en voyant Thomas boire son café dans les deux mugs en même temps. — «Il a bu son café dans les deux en même temps pour me faire rire.»
- 🚫 check said no · 🔴 : `value` Vale la peine de célébrer les anniversaires de ses proches. — «Anniversaire de Thomas, 36 ans !»

### e104 (test, fr, 1605 chars, 46.5s)
- 🟢 · ✅ e104-1: `decision` Refuse l'offre d'Orsa pour ne pas accepter une résignation. — «Donc voilà ce que j'ai décidé : je refuse l'offre d'Orsa.»
- 🚫 check said no · 🟢 : `preference` Vise un emploi du temps avec des vendredis libres pour la poterie et l'espagnol. — «Si je reste, je veux que ce soit un choix et pas une résignation.»
- 🟢 · ✅ e104-5: `reasoning` Considère que le temps libre est une alternative au salaire gelé. — «Si l'entreprise ne peut pas payer plus, elle peut me donner du temps.»
- 🟢 · ✅ e104-3: `experience` Se sent poussée vers Lyon par les coupes et la stagnation au lieu de travail. — «Ce qui me pousse vers Lyon, honnêtement, c'est surtout ce qui ne va pas ici : les coupes, Boussole en pause, le salaire gelé, la sensation de stagner.»
- 🟢 · ✅ e104-3: `opinion` Croit que partir serait une fuite et qu'elle emporterait tout son passé avec elle. — «Si je pars, je pars pour fuir. Mamie avait raison, j'emporterais tout ça dans la valise.»
- 🔴 · ✅ e104-1: `event` Envoie un email à Julien pour proposer une réduction de temps partiel avant de changer d'avis. — «J'ai écrit le mail à Julien et je l'ai envoyé à 10h58, avant de pouvoir changer d'avis.»
- 🕳️ missed e104-2: Va proposer à Sophie de passer à 80 % avec les vendredis libres.

### e113 (test, en, 1774 chars, 48.9s)
- 🚫 check said no · 🟢 : `preference` Drinks matcha latte from Kissa every day after 3pm. — «Every day I bought a matcha latte after 3pm, I woke up between 3:50 and 4:30.»
- 🚫 check said no · 🟢 : `preference` Slept until 6 or 7 on weekends when she does not go to Kissa. — «Every weekend, when I'm not at the office and don't go to Kissa, I slept until 6 or 7.»
- 🟢 · ✅ e113-2: `decision` Stopped drinking caffeine after 2pm starting last Thursday. — «So I stopped. No caffeine after 2pm, starting last Thursday.»
- 🟢 · ✅ e113-3: `experience` Slept straight through until 6:10, 6:40, and 6:25 for three consecutive nights after stopping caffeine. — «But the last three nights I slept straight through until 6:10, 6:40 and 6:25. Three nights in a row.»
- 🟢 · ✅ e113-1: `interpretation` Believes her insomnia was caused by the matcha latte rather than work stress or the Lyon trip. — «The cause of my insomnia wasn't Lyon, it wasn't the budget cuts, it wasn't my soul. It was a green drink with foam on top.»
- ⚪ · ➕ unmatched: `experience` Had a headache and was grumpy during the onboarding workshop for the first two days after stopping caffeine. — «The first two days I had a headache and was grumpy in the onboarding workshop.»

### e114 (test, mixed, 145 chars, 11.1s)
- 🟢 · ✅ e114-1: `preference` Préfère éviter la caféine l'après-midi. — «plus de caféine l'après-midi.»
- 🚫 check said no · 🔴 : `experience` A été déçue quand Bastien a insisté pour lui offrir du café. — «Il a fait une tête.»

### e115 (test, fr, 97 chars, 12.4s)
- 🟢 · ✅ e115-1: `preference` Remplace le matcha de l'après-midi par une tisane à la verveine. — «Remplacé le matcha de 16h par une tisane verveine.»
- 🟢 · ✅ e115-2: `experience` Dort pendant que ses collègues se moquent d'elle. — «Les collègues se moquent de moi. Je dors, moi.»

### e125 (test, mixed, 275 chars, 32.9s)
- 🟢 · ✅ e125-1: `experience` A dormi d'une traite pendant quatre jours sans matcha ni réveil à 4 heures. — «j'ai dormi d'une traite every single night. No matcha, no 4am.»
- 🔴 · ➕ unmatched: `preference` Aime le soleil et la chaleur. — «Four days of sun»
- 🔴 · ➕ unmatched: `experience` A reçu un mot de Mme Benali expliquant qu'elle a mangé une olive. — «Mme Benali a laissé un mot : « elle a mangé une olive, désolée ».»
- 🚫 check said no · ⚪ : `experience` A vu Pistache crier à la porte. — «Pistache was waiting by the door, screaming.»
- 🟢 · ✅ e125-2: `experience` A visualisé le logo de Hugo sous forme de roue et de vague. — «Hugo's logo already in my head : une roue, une vague.»
- ⚪ · ➕ unmatched: `experience` A voyagé en train depuis Marseille. — «Train back from Marseille.»

### e130 (test, en, 354 chars, 28.8s)
- 🟢 · ✅ e130-1: `preference` Values real conversation over language learning apps. — «real conversation beats the app by miles.»
- ❌ dropped (this memory was not kept: its quote is not in the entry): `event` Spent an hour talking about families with Mateo in Spanish. — «We talked for 30 minutes about our families, entirely in Spanish.»
- 🟢 · ✅ e130-1: `decision` Cancelled her Duolingo Super subscription. — «Came home and cancelled my Duolingo Super subscription.»
- 🟢 · ✅ e130-2: `reasoning` Plans to find another tandem partner after Mateo leaves. — «Need to find another tandem partner.»
- ⚪ · ➕ unmatched: `experience` Felt sad about the owl. — «I'm a bit sad for the owl»
- 🟢 · ➕ unmatched: `event` Learned that Mateo is returning to Valencia permanently. — «Mateo goes back to Valencia for good in mid-December.»

### e132 (test, fr, 150 chars, 15.9s)
- 🟢 · ✅ e132-1: `preference` Dessine des roues et des vagues à côté de Thomas. — «J'ai dessiné des roues et des vagues à côté de lui.»
- 🚫 check said no · ⚪ : `experience` Permet à Pistache de s'asseoir sur ses travaux. — «Pistache s'est assise sur nos deux travaux.»
- 🔴 · ➕ unmatched: `value` Apprécie l'équité de son chat. — «Chat très équitable.»

### e133 (test, en, 1669 chars, 43.7s)
- 🟢 · ✅ e133-5: `preference` Values having room to breathe by working part-time. — «I explained it's not about working less hard but about having room to breathe»
- 🟢 · ➕ unmatched: `decision` Decided to negotiate a part-time schedule with reduced salary. — «Then I asked: 80%, four days a week, Fridays off, from January. Lower salary, of course, prorated.»
- 🟢 · ➕ unmatched: `experience` Felt nervous enough to rewrite her pitch sentence nine times. — «I was so nervous I'd rewritten the sentence nine times.»
- 🟢 · ✅ e133-1: `event` Successfully secured approval for her new working arrangement. — «She came back at 4pm. Approved. 80% from January 4th, Fridays off, salary prorated»
- 🟢 · ✅ e133-3: `story` Learned that her colleague Noé was also being protected from layoffs. — «So Noé stays, at least until June. I almost cried in the corridor.»
- ⚪ · ➕ unmatched: `interpretation` Hopes that her request for flexibility will be seen as a win-win for the company. — «which costs it less.»
- 🕳️ missed e133-2: Keeps leading the design critique sessions.

### e137 (test, en, 301 chars, 33.5s)
- 🟢 · ✅ e137-3: `experience` Ran 10 km in the rain. — «Ran 10 km in the rain this morning along the canal.»
- 🚫 check said no · 🟢 : `experience` Felt a sharp pain on the outside of her left knee at km 7. — «Felt great until km 7, then a sharp pain on the outside of my left knee.»
- 🟢 · ✅ e137-2: `decision` Decided to stop running for at least a week. — «Decided: no running for at least a week.»
- 🟢 · ➕ unmatched: `preference` Plans to walk only instead of running. — «Walking only.»
- 🚫 check said no · 🟢 : `opinion` Thinks Léa is a saint. — «Léa says (by text, on a Sunday morning, she's a saint).»
- 🚫 check said no · 🟢 : `preference` Plans to use ice and stretching for her knee. — «Ice and stretching.»
- 🕳️ missed e137-1: Hurt the outside of the left knee while running (probably the IT band).

### e143 (test, en, 548 chars, 35.5s)
- 🟢 · ✅ e143-2: `opinion` Realizes rigid colleagues can still be supportive. — «Lesson: rigid on the surface isn't the same as closed.»
- 🟢 · ✅ e143-1: `experience` Had her best working session of the year with Bastien. — «Today we paired for three hours on the onboarding components and it was the best working session I've had all year.»
- 🟢 · ➕ unmatched: `value` Appreciates colleagues who protect her work. — «He also defended my work in October when nobody else did.»
- ❌ dropped (this memory was not kept: its quote is not in the entry): `reasoning` Understands rules exist to help people move fast safely. — «His 'rules' are actually there so people like me can move fast without breaking things.»
- 🟢 · ✅ e143-3: `experience` Notes how Bastien adapts his rules for good reasons. — «he bends them when there's a good reason: he added my 6px radius to the library as a token, with my name in the description.»
- 🟢 · ✅ e143-1: `decision` Corrects her previous assessment of Bastien's personality. — «I was wrong about Bastien.»

### e145 (test, fr, 146 chars, 20.9s)
- 🚫 check said no · 🔴 : `preference` Préfère finir le logo de Hugo plutôt que de corriger des copies. — «Thomas corrige ses copies, moi je finis le logo de Hugo.»
- 🚫 check said no · 🔴 : `experience` Dort sur les copies de Thomas. — «Pistache dort sur les copies, évidemment.»
- 🔴 · ✅ e145-2: `experience` Se réveille très tôt le matin. — «Grasse mat jusqu'à 8h (!!).»
- 🚫 check said no · 🔴 : `preference` Aime travailler le 11 novembre. — «11 novembre, férié.»
- 🕳️ missed e145-1: Finit le logo d'Hugo.

### e148 (test, en, 318 chars, 23.4s)
- 🟢 · ✅ e148-1: `decision` Plans a two-week trip to Mexico City and Oaxaca in April. — «Mexico is happening.»
- ⚪ · ✅ e148-2: `preference` Values the opportunity to practice Spanish. — «Now my Spanish has a deadline.»
- ❌ dropped (this memory was not kept: its quote is not in the entry): `decision` Booked flights for herself and Thomas before changing her mind. — «We booked the flights before we could chicken out.»
- 🟢 · ✅ e148-2: `preference` Needs to find a new tandem before Mateo leaves. — «Need to find a new tandem before Mateo leaves.»
