# Memory extraction: qwen3.5-4b-q4_k_m/memories-v6

36 entries, 112 proposals about the user, 0 errors, 20.8s per entry (max 38.7s).

| Measure | Result |
| --- | --- |
| Core memories found (recall) | 43/51 (84%) |
| … dev | 4/5 (80%) |
| … test | 39/46 (85%) |
| … fr | 15/21 (71%) |
| … en | 22/24 (92%) |
| … mixed | 6/6 (100%) |
| … long | 9/12 (75%) |
| Core memories found by an accurate statement (hand-graded) | 40/51 (78%) |
| Kept proposals: accurate (hand-graded) | 76/104 (73%) |
| Kept proposals: true but trivial | 16/104 (15%) |
| Kept proposals: wrong | 12/104 (12%) |
| Optional memories found | 19/35 (54%) |
| Dropped: quote not in the entry | 8/112 (7%) |
| Kept proposals grounded in a gold passage | 73/104 (70%) |
| Kind agrees with gold (grounded only) | 54/73 (74%) |
| Misattributed (trap fired) | 2/104 (2%) |
| Wrong language | 0/104 (0%) |
| First person or "the user" | 0/104 (0%) |
| Kept on entries with nothing to remember | 2 |

## The check (flags, does not drop)

| Measure | Result |
| --- | --- |
| Doubted | 20/104 (19%) |
| … wrong proposals doubted (caught) | 7/12 (58%) |
| … trivial proposals doubted | 5/16 (31%) |
| … accurate proposals doubted | 8/76 (11%) |
| Wrong among doubted | 7/20 (35%) |
| Wrong among not doubted | 5/84 (6%) |

## Labels (prompt v6)

Marked as about someone else (no statement): 20. Status: did 45, feels_or_thinks 46, habit 9, wants_or_plans 12.

## Details

Hand grades: 🟢 accurate · ⚪ trivial · 🔴 wrong

✅ grounded in gold · ➕ not in gold (read it: extra or wrong) · 🕳️ missed core memory

### e001 (dev, fr, 391 chars, 16.3s)
- 👥 about someone else (no statement): «Pistache boude depuis qu'on est revenus de Bretagne, elle dort sur le pull de Thomas et refuse de me regarder.»
- 🟢 · ✅ e001-1: `idea` Veut tenir ce journal tous les jours cette année. — «J'ai envie de tenir ce journal tous les jours cette année, au moins quelques lignes.»
- 🟢 · ✅ e001-2, e001-3: `idea` Veut mieux dormir, reprendre la poterie, courir régulièrement et arrêter de dire oui à tout au boulot. — «Objectifs flous : mieux dormir, reprendre la poterie, courir régulièrement, et arrêter de dire oui à tout au boulot.»

### e002 (dev, en, 127 chars, 9.8s)
- ⚪ · ➕ unmatched · ❓ doubted: `experience` Is surprised the holidays are over. — «Thomas is already grading his first batch of essays on the kitchen table, red pen and all.»
- 👥 about someone else (no statement): «Thomas is already grading his first batch of essays on the kitchen table, red pen and all.»

### e003 (dev, fr, 113 chars, 8.8s)
- 🔴 · ➕ unmatched · ⚠️ misattributed? (the cat knocked the basil over) · ❓ doubted: `fact` A encore fait tomber le basilic de l'étagère en la regardant droit dans les yeux. — «Pistache a encore fait tomber le basilic de l'étagère en me regardant droit dans les yeux.»

### e005 (dev, fr, 75 chars, 14.1s)
- 🟢 · ✅ e005-1: `experience` Se réveille à 4h10. — «Réveillée à 4h10.»
- ❌ dropped (this memory was not kept: its quote is not in the entry): `experience` Se réveille à 4h10 régulièrement. — «Encore.»
- 🔴 · ➕ unmatched · ❓ doubted: `opinion` Trouve le plafond intéressant à 4h10. — «Le plafond est très intéressant à cette heure-là.»

### e010 (dev, fr, 213 chars, 11.1s)
- 👥 about someone else (no statement): «Lyon ? Et tu ferais quoi, tu mangerais des quenelles tous les soirs ?»
- ⚪ · ➕ unmatched · ❓ doubted: `event` A pris des pâtes au pesto au lieu de parler de Lyon. — «On est passés à autre chose. Pâtes au pesto, série, dodo.»
- 🕳️ missed e010-1: A parlé à Thomas du message de la recruteuse pour un poste à Lyon.

### e012 (test, mixed, 251 chars, 20.3s)
- ⚪ · ➕ unmatched · ⚠️ misattributed? (Bastien is the design-system lead and gave the spacing lecture): `experience` A été expliquée pendant vingt minutes que chaque espacement doit être un multiple de 4. — «Bastien, le nouveau lead design system, m'a expliqué pendant vingt minutes why every spacing must be a multiple of 4.»
- ⚪ · ✅ e012-2 · ❓ doubted: `opinion` Estime que Bastien ignore qu'elle sait déjà cela. — «Genre, je sais, Bastien.»
- 🟢 · ✅ e012-1: `fact` Est designer depuis huit ans. — «Je suis designer depuis huit ans.»
- ⚪ · ➕ unmatched: `event` A bu une bière tiède avant de rentrer. — «Bref, j'ai bu une bière tiède et je suis rentrée.»

### e016 (test, fr, 278 chars, 13.5s)
- 🟢 · ➕ unmatched · ❓ doubted: `experience` A couru 8 km sans que ses genoux ne lâchent. — «Les genoux ont tenu.»
- 🟢 · ✅ e016-2: `decision` Veut s'inscrire à une course de 10 km en octobre. — «Je veux m'inscrire à une course de 10 km en octobre, ça me ferait un objectif.»
- 🕳️ missed e016-1: A couru 8 km en 46 minutes aux Buttes-Chaumont.

### e017 (test, en, 277 chars, 13.5s)
- 👥 about someone else (no statement): «He's been at the port authority in Marseille for six years and says he's thinking of quitting to open a bike repair shop.»
- 👥 about someone else (no statement): «He's been fixing bikes for friends in his garage forever, so it's not crazy.»
- 🟢 · ✅ e017-2 · ❓ doubted: `interpretation` Worries that her mother will be upset about her brother quitting his job. — «Mum will freak out though.»
- 🕳️ missed e017-1: Has a brother, Hugo.

### e018 (test, en, 259 chars, 24.3s)
- 🟢 · ✅ e018-1: `event` Started Spanish on Duolingo this morning. — «Started Spanish on Duolingo this morning!»
- 🟢 · ✅ e018-2: `reasoning` Wants to be able to speak Spanish beyond pointing at menus. — «Thomas and I keep talking about going to Mexico next spring, so I want to be able to do more than point at menus.»
- 🟢 · ✅ e018-4: `preference` Plans to study Spanish for ten minutes a day. — «Ten minutes a day.»
- ⚪ · ➕ unmatched: `interpretation` Finds the little owl strangely motivating. — «The little owl is weirdly motivating.»
- 🟢 · ✅ e018-3: `interpretation` Thinks the app might be all she needs. — «Honestly I think this app might be all I need.»

### e021 (test, fr, 1718 chars, 36.9s)
- 🔴 · ➕ unmatched: `experience` Est impressionnée par l'ampleur de la réunion. — «Grosse journée.»
- ❌ dropped (this memory was not kept: its quote is not in the entry): `event` A pris connaissance d'une réduction budgétaire de vingt pour cent. — «Coupé budgétaire de 20 % sur l'ensemble des équipes produit et marketing.»
- 🟢 · ✅ e021-1: `event` A appris que les recrutements sont suspendus. — «Gel des embauches jusqu'à nouvel ordre.»
- 🟢 · ➕ unmatched: `event` A appris la perte de deux collaborateurs après deux ans de collaboration. — «Tous les contrats freelance arrêtés à la fin du mois, ce qui veut dire qu'on perd Antoine, l'illustrateur, et la rédactrice UX qui bossait avec nous depuis deux ans.»
- 🟢 · ✅ e021-5: `experience` S'est sentie énervée par les commentaires de Bastien. — «Bastien a dit très fort que c'était « une opportunité pour se concentrer sur l'essentiel », ce qui m'a un peu énervée.»
- 🟢 · ➕ unmatched: `experience` S'est sentie anxieuse lors d'une demande de Sophie. — «Sophie m'a demandé de passer dans la petite salle. J'ai cru que c'était pour moi, j'avais le cœur qui tapait.»
- 🕳️ missed e021-2: Son poste n'est pas menacé, d'après Sophie.
- 🕳️ missed e021-3: Sait que le contrat de Noé ne sera pas renouvelé et déteste devoir garder le secret.

### e023 (test, en, 274 chars, 17.7s)
- 🟢 · ✅ e023-2: `event` Was rejected by Bastien for a new button variant. — «Bastien rejected my new button variant for the Boussole onboarding because it 'doesn't exist in the library'.»
- 🟢 · ✅ e023-1: `opinion` Finds Bastien rigid and focused on rules for the sake of rules. — «He's so rigid. Rules for the sake of rules.»
- 🟢 · ✅ e023-1: `opinion` Does not expect to enjoy working with Bastien. — «I don't think I'm going to enjoy working with him.»

### e026 (test, mixed, 129 chars, 11.7s)
- ⚪ · ➕ unmatched: `experience` A mangé sa salade en silence. — «J'ai mangé ma salade en silence.»
- ⚪ · ✅ e026-1: `interpretation` Perçoit des rumeurs concernant des licenciements. — «everyone's talking about the cuts.»

### e040 (test, en, 137 chars, 16.7s)
- 🟢 · ✅ e040-1: `preference` Considers her ten minutes at the café her favourite of the day. — «My favourite ten minutes of the day.»
- 🟢 · ✅ e040-1: `preference` Drinks a matcha latte at Kissa in the afternoon. — «Afternoon matcha latte at Kissa, the tiny café downstairs from the office.»
- 🟢 · ➕ unmatched: `preference` Prefers her afternoon break to involve a matcha latte rather than coffee. — «At least it's not coffee.»

### e041 (test, fr, 304 chars, 22.1s)
- 🟢 · ✅ e041-4: `experience` Trouve que ses nuits s'aggravent. — «Les nuits sont de pire en pire.»
- 🟢 · ✅ e041-1: `experience` Se réveille toujours entre 4h et 4h30 et ne peut pas se rendormir. — «Je me réveille toujours entre 4h et 4h30, et impossible de me rendormir.»
- 🟢 · ✅ e041-3: `event` A mis le téléphone dans la cuisine ce soir. — «On a mis le téléphone dans la cuisine ce soir.»
- 🟢 · ✅ e041-2: `reasoning` Pense que le stress du travail est la cause. — «Je pense que c'est le stress du boulot.»

### e044 (test, en, 267 chars, 25.6s)
- 🟢 · ✅ e044-2: `fact` Maintains a 12-day Duolingo streak. — «Duolingo streak: 12 days.»
- 🟢 · ✅ e044-2: `opinion` Believes she knows zero sentences of Spanish. — «Spanish I can actually speak: zero sentences.»
- 🟢 · ➕ unmatched · ❓ doubted: `event` Attempted to speak Spanish to Thomas about her day, saying only 'yo como una manzana'. — «I tried to tell Thomas what I did today in Spanish and only managed 'yo como una manzana'.»
- 🟢 · ✅ e044-1: `opinion` Is beginning to believe the app functions as a game rather than a teacher. — «I'm starting to think this app is a game, not a teacher.»
- 🟢 · ✅ e044-1: `opinion` Feels the app rewards attendance instead of actual learning. — «It rewards me for showing up, not for learning.»

### e054 (test, en, 404 chars, 19.6s)
- 👥 about someone else (no statement): «He explained that for a teacher, moving isn't just quitting: he'd have to ask for a 'mutation' to the Lyon académie, and with his points it could take years.»
- 👥 about someone else (no statement): «He said 'I'm not saying no, I'm saying it costs me more than it costs you.'»
- 🟢 · ✅ e054-1 · ❓ doubted: `opinion` Hates that Thomas's situation is more expensive than hers. — «That's true and I hate it.»
- 🟢 · ✅ e054-1: `event` Had a long talk with Thomas about Lyon. — «Long talk with Thomas about Lyon tonight, the real one.»
- 👥 about someone else (no statement): «He was calmer than last week.»

### e062 (test, fr, 449 chars, 24.5s)
- 🟢 · ✅ e062-1: `event` A fait une randonnée de 14 km avec Thomas. — «Grande randonnée en forêt de Fontainebleau avec Thomas : 14 km autour des gorges d'Apremont.»
- 🟢 · ✅ e062-2: `event` A marché plutôt que de courir lors de la randonnée. — «On a marché, pas couru (Thomas dit que la course c'est « mon truc à moi »).»
- ⚪ · ➕ unmatched: `event` A pique-niqué avec des sandwichs, des pommes et du thé sur un rocher. — «On a pique-niqué sur un gros rocher plat : sandwichs comté-cornichons, pommes, thermos de thé.»
- 🟢 · ✅ e062-3: `interpretation` A trouvé agréable de ne pas parler de Lyon. — «On n'a pas parlé de Lyon une seule fois. C'était volontaire et c'était bien.»

### e069 (test, mixed, 384 chars, 32.1s)
- 🟢 · ✅ e069-1: `event` A fait son premier tandem d'espagnol avec Mateo. — «Premier tandem d'espagnol tonight with Mateo, un mec de Valence qui veut améliorer son français.»
- 🟢 · ➕ unmatched · ❓ doubted: `event` S'est retrouvée avec Mateo dans un café à Oberkampf pour une heure de tandem linguistique. — «On s'est retrouvés dans un café à Oberkampf : 45 min en espagnol, 45 min en français.»
- 🟢 · ✅ e069-2: `opinion` Est impressionnée par l'efficacité du tandem linguistique par rapport à Duolingo. — «J'ai plus parlé en une heure qu'en trois semaines de Duolingo.»
- 🟢 · ➕ unmatched: `event` A corrigé Mateo sur son utilisation de « je suis excité ». — «He corrected me gently, I corrected his « je suis excité » (lol).»
- 🟢 · ✅ e069-2: `opinion` Trouve le tandem linguistique beaucoup plus efficace que les applications d'apprentissage. — «This is SO much better than the app.»
- 🟢 · ✅ e069-1: `decision` Planifie de reprendre le tandem linguistique la semaine prochaine. — «On recommence la semaine prochaine.»

### e071 (test, en, 186 chars, 8.2s)
- 🟢 · ✅ e071-1: `opinion` Appreciates seeing Thomas love his job. — «I love when he loves his job.»

### e075 (test, fr, 553 chars, 28.9s)
- ❌ dropped (this memory was not kept: its quote is not in the entry): `decision` Veut un salaire de 10 000 euros de plus, un poste de lead avec une équipe, une boîte qui investit, des loyers plus bas, Léa qui part, Marseille et Hugo à une heure et quarante minutes de train, et la Croix-Rousse. — «Pour : +10k de salaire ; un vrai poste de lead avec une équipe ; une boîte qui investit au lieu de couper ; des loyers plus bas (en théorie) ; Léa part de toute façon ; Marseille et Hugo à 1h40 de train ; la Croix-Rousse.»
- ❌ dropped (this memory was not kept: its quote is not in the entry): `reasoning` Peut être tentée de partir pour fuir le travail plutôt que pour aller vers quelque chose. — «Contre : Thomas et sa mutation qui peut prendre des années ; Inès ; l'atelier de poterie et Mireille ; mon parcours de course ; recommencer de zéro socialement à 34 ans ; partir peut-être pour fuir le boulot plutôt que pour aller vers quelque chose.»
- 🟢 · ✅ e075-1 · ❓ doubted: `interpretation` Trouve le point de partir pour fuir le travail plutôt que pour aller vers quelque chose le plus dérangeant. — «Le dernier point est celui qui me dérange le plus.»
- 🕳️ missed e075-2: A 34 ans.

### e080 (test, fr, 137 chars, 7.6s)
- 👥 about someone else (no statement): «Thomas rentre épuisé du lycée de Montreuil, une réunion parents-profs qui a dégénéré.»
- 👥 about someone else (no statement): «On a mangé des œufs au plat devant une série nulle.»

### e090 (test, en, 366 chars, 22.0s)
- 🔴 · ✅ e090-2 · ❓ doubted: `idea` Plans to move to Lyon. — «He said that if I really want Lyon, he'll follow, take a year of unpaid leave if needed, and figure it out.»
- 👥 about someone else (no statement): «But that he'd be sad, and he didn't want to hide it.»
- 🟢 · ✅ e090-1: `opinion` Does not want Thomas to sacrifice anything. — «I said I didn't want him to sacrifice anything.»
- 👥 about someone else (no statement): «He said 'that's what couples do sometimes'.»
- ⚪ · ➕ unmatched: `event` Did not decide anything before going to bed. — «We went to bed without deciding anything.»
- 🟢 · ✅ e090-3: `interpretation` Reflects on Thomas's expression. — «I keep thinking about the face he made.»

### e096 (test, fr, 55 chars, 3.1s)

### e101 (test, fr, 399 chars, 25.5s)
- 🟢 · ✅ e101-1: `event` A offert deux mugs bleus de l'atelier à Thomas. — «Je lui ai offert les deux mugs bleus de l'atelier.»
- ❌ dropped (this memory was not kept: its quote is not in the entry): `event` A été reconnue par Thomas comme étant la créatrice des mugs. — «Il a reconnu tout de suite que c'était moi qui les avais faits.»
- ❌ dropped (this memory was not kept: its quote is not in the entry): `event` A fait rire Thomas en buvant son café dans les deux mugs simultanément. — «Il a bu son café dans les deux en même temps pour me faire rire.»
- ⚪ · ➕ unmatched: `event` A dîné au restaurant géorgien de la rue de la Fontaine-au-Roi avec Thomas. — «Dîner au restaurant géorgien de la rue de la Fontaine-au-Roi : khatchapouri, khinkalis, un vin orange très bizarre.»
- 🟢 · ➕ unmatched: `event` A reçu de Thomas l'assurance que cette année avait été belle. — «Il m'a dit « quelle que soit ta décision, cette année était belle ».»

### e104 (test, fr, 1605 chars, 34.2s)
- 🟢 · ✅ e104-3: `opinion` Trouve que le gel du salaire et la stagnation sont les raisons principales de son envie de partir. — «Ce qui me pousse vers Lyon, honnêtement, c'est surtout ce qui ne va pas ici : les coupes, Boussole en pause, le salaire gelé, la sensation de stagner.»
- 🟢 · ✅ e104-1: `decision` A refusé l'offre d'emploi d'Orsa. — «Donc voilà ce que j'ai décidé : je refuse l'offre d'Orsa.»
- 🟢 · ✅ e104-2: `decision` Planifie de demander un rendez-vous à Sophie lundi pour négocier 80 % de son temps de travail en échange de jours libres. — «Et lundi, je demande un rendez-vous à Sophie pour lui proposer de passer à 80 %, avec mes vendredis libres, pour avoir du temps pour la poterie, l'espagnol et peut-être des projets perso.»
- 🔴 · ✅ e104-1: `event` A envoyé un email à Julien à 10h58 sans pouvoir se rétracter. — «J'ai écrit le mail à Julien et je l'ai envoyé à 10h58, avant de pouvoir changer d'avis.»
- 👥 about someone else (no statement): «Il m'a répondu vingt minutes plus tard : « Dommage pour nous, mais je comprends. La porte reste ouverte. »»

### e113 (test, en, 1774 chars, 37.4s)
- ⚪ · ✅ e113-1: `interpretation` Finds the correlation between after-3pm matcha lattes and early waking ridiculous. — «The pattern is ridiculous once you see it. Every day I bought a matcha latte after 3pm, I woke up between 3:50 and 4:30.»
- ❌ dropped (this memory was not kept: its quote is not in the entry): `experience` Analyzed six weeks of sleep tracker data against calendar and bank statements. — «I went back through the sleep tracker data for the last six weeks and cross-checked with my calendar and my bank statements.»
- 🔴 · ➕ unmatched · ❓ doubted: `event` Told Léa she was being sage about her caffeine habits. — «I had literally told Léa I was 'sage'.»
- 🟢 · ✅ e113-2: `decision` Stopped consuming caffeine after 2pm starting last Thursday. — «So I stopped. No caffeine after 2pm, starting last Thursday.»
- ⚪ · ➕ unmatched: `experience` Experienced a headache and was grumpy in the onboarding workshop for the first two days. — «The first two days I had a headache and was grumpy in the onboarding workshop.»
- 🟢 · ✅ e113-1: `interpretation` Believes the cause of her insomnia was a green drink with foam on top. — «The cause of my insomnia wasn't Lyon, it wasn't the budget cuts, it wasn't my soul. It was a green drink with foam on top.»
- 🕳️ missed e113-3: Has slept through until about 6am since stopping.

### e114 (test, mixed, 145 chars, 14.2s)
- ⚪ · ➕ unmatched: `experience` A reçu un café apporté par Bastien sans avoir demandé. — «Bastien m'a apporté un café sans que je demande.»
- 🟢 · ✅ e114-1: `experience` A refusé le café pour éviter la caféine l'après-midi. — «I said no thanks, plus de caféine l'après-midi.»
- 👥 about someone else (no statement): «Il a fait une tête.»

### e115 (test, fr, 97 chars, 11.5s)
- ⚪ · ➕ unmatched · ❓ doubted: `opinion` Se sent moquée par ses collègues. — «Les collègues se moquent de moi.»
- 🔴 · ✅ e115-2 · ❓ doubted: `opinion` Se sent fatiguée. — «Je dors, moi.»
- 🕳️ missed e115-1: A remplacé le matcha de 16h par une tisane verveine.

### e125 (test, mixed, 275 chars, 16.9s)
- 🔴 · ✅ e125-1: `experience` A dormi quatre jours entiers sans interruption. — «Four days of sun, et j'ai dormi d'une traite every single night.»
- 🔴 · ✅ e125-2: `interpretation` A l'image de Hugo en tête. — «Hugo's logo already in my head : une roue, une vague.»
- 👥 about someone else (no statement): «Pistache was waiting by the door, screaming.»
- 👥 about someone else (no statement): «Mme Benali a laissé un mot : « elle a mangé une olive, désolée ».»

### e130 (test, en, 354 chars, 30.2s)
- 🔴 · ➕ unmatched: `event` Rode a tandem with Mateo for the fourth time. — «Fourth tandem with Mateo.»
- 🟢 · ✅ e130-3: `event` Spoke with Mateo for thirty minutes about their families entirely in Spanish while checking her phone only once. — «We talked for 30 minutes about our families, entirely in Spanish, and I only checked my phone once.»
- 🟢 · ✅ e130-1: `event` Cancelled her Duolingo Super subscription after returning home. — «Came home and cancelled my Duolingo Super subscription.»
- 🟢 · ✅ e130-1: `opinion` Feels sad for the owl but believes real conversation is far superior to the app. — «I'm a bit sad for the owl but real conversation beats the app by miles.»
- 🟢 · ➕ unmatched · ❓ doubted: `opinion` Is disappointed that Mateo is returning to Valencia permanently in mid-December. — «Bad news: Mateo goes back to Valencia for good in mid-December.»
- 🟢 · ✅ e130-2: `decision` Plans to find another tandem partner. — «Need to find another tandem partner.»

### e132 (test, fr, 150 chars, 16.0s)
- 🔴 · ➕ unmatched · ❓ doubted: `experience` Assiste Thomas à la correction de copies. — «Thomas corrige encore des copies.»
- 🟢 · ✅ e132-1: `event` A dessiné des roues et des vagues à côté de Thomas. — «J'ai dessiné des roues et des vagues à côté de lui.»
- ⚪ · ➕ unmatched · ❓ doubted: `event` A vu Pistache s'asseoir sur ses deux dessins. — «Pistache s'est assise sur nos deux travaux.»

### e133 (test, en, 1669 chars, 38.7s)
- 🟢 · ➕ unmatched: `experience` Was extremely nervous about the meeting. — «I was so nervous I'd rewritten the sentence nine times.»
- 👥 about someone else (no statement): «Her shoulders dropped about ten centimetres.»
- 🟢 · ✅ e133-5: `decision` Explained that the arrangement was about having room to breathe rather than working less hard. — «I explained it's not about working less hard but about having room to breathe, and that if the company can't give raises right now, it can give time, which costs it less.»
- 🟢 · ✅ e133-1, e133-2: `event` Was approved to work 80% from January 4th with Fridays off and a prorated salary. — «Approved. 80% from January 4th, Fridays off, salary prorated, and she wants me to keep leading the critique sessions.»
- 🟢 · ✅ e133-3: `experience` Almost cried in the corridor after learning Noé would stay until June. — «So Noé stays, at least until June. I almost cried in the corridor. That secret had been sitting on my chest since September.»
- ❌ dropped (this memory was not kept: its quote is not in the entry): `reasoning` Felt it was dishonest not to tell Sophie about the Orsa offer. — «I hadn't planned to [tell her about the Orsa offer], but it felt dishonest not to.»

### e137 (test, en, 301 chars, 33.4s)
- 🟢 · ✅ e137-3: `experience` Ran 10 km in the rain this morning along the canal. — «Ran 10 km in the rain this morning along the canal.»
- 🟢 · ✅ e137-1 · ❓ doubted: `experience` Felt great until km 7, then experienced a sharp pain on the outside of her left knee. — «Felt great until km 7, then a sharp pain on the outside of my left knee.»
- 🟢 · ➕ unmatched: `experience` Limped the last two km. — «Limped the last two km.»
- 🟢 · ✅ e137-1: `reasoning` Thinks the pain is probably the IT band because Léa says so. — «Probably the IT band, Léa says (by text, on a Sunday morning, she's a saint).»
- 🟢 · ✅ e137-2: `decision` Decided to stop running for at least a week and walk only while using ice and stretching. — «Decided: no running for at least a week. Walking only. Ice and stretching.»

### e143 (test, en, 548 chars, 37.6s)
- 🟢 · ➕ unmatched: `opinion` Thought Bastien was rigid and that she would never enjoy working with him. — «I said in September he was rigid and that I'd never enjoy working with him.»
- 🟢 · ✅ e143-1: `experience` Had the best working session of the year with Bastien. — «Today we paired for three hours on the onboarding components and it was the best working session I've had all year.»
- 👥 about someone else (no statement): «He added my 6px radius to the library as a token, with my name in the description.»
- 👥 about someone else (no statement): «He also defended my work in October when nobody else did.»
- 🟢 · ✅ e143-2: `interpretation` Believes that being rigid on the surface is not the same as being closed. — «Lesson: rigid on the surface isn't the same as closed.»

### e145 (test, fr, 146 chars, 11.9s)
- 🔴 · ✅ e145-1 · ❓ doubted: `event` A terminé le logo de Hugo. — «Thomas corrige ses copies, moi je finis le logo de Hugo.»
- 👥 about someone else (no statement): «Pistache dort sur les copies, évidemment.»

### e148 (test, en, 318 chars, 32.9s)
- 🟢 · ✅ e148-1: `decision` Decided to go to Mexico. — «Mexico is happening.»
- 🟢 · ✅ e148-1, e148-3: `event` Planned a two-week trip to Mexico City and Oaxaca from April 11 to 26. — «Two weeks in April, during his spring holidays, April 11 to 26: Mexico City first, then Oaxaca.»
- 🟢 · ✅ e148-1: `event` Booked flights for 740 euros each with a stopover in Madrid. — «We booked the flights before we could chicken out, 740 € each with a stopover in Madrid.»
- 🟢 · ✅ e148-2: `opinion` Feels that her Spanish skills are now under pressure. — «Now my Spanish has a deadline.»
- 🟢 · ✅ e148-2: `decision` Plans to find a new tandem before Mateo leaves. — «Need to find a new tandem before Mateo leaves.»
