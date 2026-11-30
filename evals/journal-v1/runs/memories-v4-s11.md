# Memory extraction: qwen3.5-4b-q4_k_m/memories-v4

36 entries, 156 proposals about the user, 0 errors, 19.0s per entry (max 35.1s).

| Measure | Result |
| --- | --- |
| Core memories found (recall) | 43/51 (84%) |
| … dev | 5/5 (100%) |
| … test | 38/46 (83%) |
| … fr | 16/21 (76%) |
| … en | 21/24 (88%) |
| … mixed | 6/6 (100%) |
| … long | 6/12 (50%) |
| Core memories found by an accurate statement (hand-graded) | 40/51 (78%) |
| Kept proposals: accurate (hand-graded) | 81/151 (54%) |
| Kept proposals: true but trivial | 27/151 (18%) |
| Kept proposals: wrong | 43/151 (28%) |
| Optional memories found | 22/35 (63%) |
| Dropped: quote not in the entry | 5/156 (3%) |
| Kept proposals grounded in a gold passage | 84/151 (56%) |
| Kind agrees with gold (grounded only) | 49/84 (58%) |
| Misattributed (trap fired) | 7/151 (5%) |
| Wrong language | 0/151 (0%) |
| First person or "the user" | 0/151 (0%) |
| Kept on entries with nothing to remember | 8 |

## Details

Hand grades: 🟢 accurate · ⚪ trivial · 🔴 wrong

✅ grounded in gold · ➕ not in gold (read it: extra or wrong) · 🕳️ missed core memory

### e001 (dev, fr, 391 chars, 26.5s)
- 🟢 · ✅ e001-1: `preference` Tient un journal tous les jours cette année. — «J'ai envie de tenir ce journal tous les jours cette année, au moins quelques lignes.»
- 🟢 · ✅ e001-2, e001-3: `value` Veut arrêter de dire oui à tout au boulot. — «Objectifs flous : mieux dormir, reprendre la poterie, courir régulièrement, et arrêter de dire oui à tout au boulot.»
- ⚪ · ✅ e001-4: `experience` A un pistache qui boude et refuse de la regarder. — «Pistache boude depuis qu'on est revenus de Bretagne, elle dort sur le pull de Thomas et refuse de me regarder.»
- 🟢 · ✅ e001-2, e001-3: `value` Vise à mieux dormir. — «Objectifs flous : mieux dormir, reprendre la poterie, courir régulièrement, et arrêter de dire oui à tout au boulot.»
- 🟢 · ✅ e001-2, e001-3: `value` Vise à reprendre la poterie. — «Objectifs flous : mieux dormir, reprendre la poterie, courir régulièrement, et arrêter de dire oui à tout au boulot.»
- 🟢 · ✅ e001-2, e001-3: `value` Vise à courir régulièrement. — «Objectifs flous : mieux dormir, reprendre la poterie, courir régulièrement, et arrêter de dire oui à tout au boulot.»

### e002 (dev, en, 127 chars, 8.7s)
- 🔴 · ➕ unmatched · ⚠️ misattributed? (Thomas grades essays): `experience` Grades essays on the kitchen table. — «Thomas is already grading his first batch of essays on the kitchen table, red pen and all.»
- ⚪ · ➕ unmatched: `experience` Feels the holidays are over. — «Can't believe the holidays are over.»

### e003 (dev, fr, 113 chars, 10.1s)
- 🔴 · ➕ unmatched: `preference` Préfère le café avec du pain grillé. — «Café, tartines, pluie.»
- 🔴 · ➕ unmatched: `experience` Regarde droit dans les yeux quand le chat fait tomber des objets. — «Pistache a encore fait tomber le basilic de l'étagère en me regardant droit dans les yeux.»

### e005 (dev, fr, 75 chars, 9.1s)
- 🟢 · ✅ e005-1: `experience` Se réveille à 4h10. — «Réveillée à 4h10.»
- 🔴 · ➕ unmatched: `preference` Note l'intérêt du plafond à l'aube. — «Le plafond est très intéressant à cette heure-là.»

### e010 (dev, fr, 213 chars, 10.6s)
- 🔴 · ✅ e010-1: `experience` Raconte des messages de recruteurs à des collègues lors des dîners. — «J'ai raconté le message de la recruteuse à Thomas pendant le dîner»
- 🔴 · ➕ unmatched: `experience` Échange des anecdotes professionnelles avec des amis ou des collègues. — «On est passés à autre chose.»

### e012 (test, mixed, 251 chars, 20.8s)
- 🔴 · ➕ unmatched: `preference` Préfère que les espacements soient des multiples de 4. — «why every spacing must be a multiple of 4.»
- 🟢 · ✅ e012-1: `experience` A travaillé huit ans dans le design. — «Je suis designer depuis huit ans.»
- 🔴 · ➕ unmatched: `event` A bu une bière tiède pendant une réunion d'équipe. — «j'ai bu une bière tiède»
- 🟢 · ✅ e012-2: `opinion` Estime que les règles de Bastien sont évidentes. — «Genre, je sais, Bastien.»
- ⚪ · ➕ unmatched: `event` A terminé la réunion et est rentrée. — «et je suis rentrée.»
- 🔴 · ➕ unmatched: `event` A assisté à une séance de dégustation de bière au bureau. — «Friday drinks au bureau.»

### e016 (test, fr, 278 chars, 20.2s)
- 🟢 · ✅ e016-1: `experience` Courut 8 km en 46 minutes aux Buttes-Chaumont. — «Course ce matin aux Buttes-Chaumont : 8 km en 46 minutes, trois tours du parc plus l'aller-retour.»
- 🟢 · ✅ e016-2: `preference` Vise une course de 10 km en octobre. — «Je veux m'inscrire à une course de 10 km en octobre, ça me ferait un objectif.»
- 🔴 · ➕ unmatched: `experience` Soutint ses genoux pendant la course. — «Les genoux ont tenu.»
- ⚪ · ➕ unmatched: `experience` Observa des gens pratiquant le tai-chi près du temple de la Sibylle. — «Il y avait plein de gens qui faisaient du tai-chi près du temple de la Sibylle.»

### e017 (test, en, 277 chars, 19.2s)
- 🟢 · ✅ e017-1: `preference` Values family connections by calling his brother Hugo. — «Called my brother Hugo tonight.»
- 🟢 · ➕ unmatched: `opinion` Thinks his brother's plan to open a bike repair shop is reasonable. — «He's been fixing bikes for friends in his garage forever, so it's not crazy.»
- ⚪ · ✅ e017-2: `experience` Waits for his mother's reaction to his brother's career change. — «Mum will freak out though.»
- 🟢 · ➕ unmatched: `opinion` Perceives his brother as restless. — «He sounds restless.»
- 🟢 · ➕ unmatched: `fact` Knows his brother has worked at the port authority in Marseille for six years. — «He's been at the port authority in Marseille for six years»

### e018 (test, en, 259 chars, 21.5s)
- 🟢 · ✅ e018-4: `preference` Learns Spanish on Duolingo for ten minutes daily. — «Ten minutes a day.»
- ❌ dropped (this memory was not kept: its quote is not in the entry): `value` Plans to visit Mexico next spring. — «Thomas and I keep talking about going to Mexico next spring.»
- ⚪ · ➕ unmatched: `preference` Finds the owl mascot motivating. — «The little owl is weirdly motivating.»
- 🟢 · ✅ e018-3: `opinion` Believes the app is sufficient for current needs. — «Honestly I think this app might be all I need.»
- ❌ dropped (this memory was not kept: its quote is not in the entry): `experience` Talks with Thomas about future travel plans. — «Thomas and I keep talking about going to Mexico next spring.»
- 🔴 · ✅ e018-1: `preference` Starts language learning sessions in the morning. — «Started Spanish on Duolingo this morning!»
- 🕳️ missed e018-2: Talks with Thomas about going to Mexico next spring.

### e021 (test, fr, 1718 chars, 34.0s)
- 🔴 · ✅ e021-5 · ⚠️ misattributed? (the CEO kept saying sobriété): `opinion` Est énervée par les discours de sobriété d'un nouveau manager. — «Bastien a dit très fort que c'était « une opportunité pour se concentrer sur l'essentiel », ce qui m'a un peu énervée.»
- 🟢 · ➕ unmatched: `experience` Est incapable de se concentrer sur son travail après une annonce de coupe budgétaire. — «J'ai passé l'après-midi à faire semblant de travailler sur les écrans de Boussole. Impossible de me concentrer.»
- 🟢 · ➕ unmatched: `experience` Doit supporter le fait que son collègue junior perde son contrat sans le savoir. — «Je vais devoir le regarder dans les yeux tous les jours en sachant ça.»
- 🔴 · ➕ unmatched: `preference` Compte les répétitions des mots clés lors de réunions importantes. — «Il a utilisé le mot « sobriété » au moins six fois. J'ai compté.»
- 🔴 · ➕ unmatched: `experience` Se sent menacée par les annonces de coupes budgétaires et de gel des embauches. — «Ça n'a pas raté.»
- 🟢 · ✅ e021-4: `opinion` Doute de la viabilité d'un projet qui ne rapporte rien actuellement. — «Je me demande si le projet va survivre à tout ça, vu qu'il ne rapporte rien pour l'instant.»
- 🕳️ missed e021-1: Son entreprise coupe 20 % du budget produit et marketing et gèle les embauches.
- 🕳️ missed e021-2: Son poste n'est pas menacé, d'après Sophie.
- 🕳️ missed e021-3: Sait que le contrat de Noé ne sera pas renouvelé et déteste devoir garder le secret.

### e023 (test, en, 274 chars, 14.9s)
- 🔴 · ✅ e023-2: `experience` Rejected a new button variant by a colleague. — «Bastien rejected my new button variant for the Boussole onboarding because it 'doesn't exist in the library'.»
- 🟢 · ✅ e023-1: `opinion` Finds a colleague too rigid. — «He's so rigid. Rules for the sake of rules.»
- 🔴 · ✅ e023-1: `decision` Decides not to enjoy working with a colleague. — «I don't think I'm going to enjoy working with him.»

### e026 (test, mixed, 129 chars, 15.1s)
- ⚪ · ➕ unmatched: `preference` Mange sa salade en silence. — «J'ai mangé ma salade en silence.»
- ⚪ · ✅ e026-1: `experience` Écoute les rumeurs sur les licenciements. — «everyone's talking about the cuts.»
- ⚪ · ➕ unmatched: `experience` Participe à un déjeuner d'équipe. — «Lunch avec l'équipe»

### e040 (test, en, 137 chars, 10.1s)
- 🟢 · ✅ e040-1: `preference` Drinks matcha latte at a tiny café. — «Afternoon matcha latte at Kissa, the tiny café downstairs from the office.»
- 🟢 · ➕ unmatched: `preference` Prefers matcha latte to coffee. — «At least it's not coffee.»

### e041 (test, fr, 304 chars, 14.9s)
- 🟢 · ✅ e041-1: `experience` Se réveille entre 4h et 4h30 chaque nuit. — «Je me réveille toujours entre 4h et 4h30, et impossible de me rendormir.»
- 🟢 · ✅ e041-3: `preference` Place le téléphone dans la cuisine avant de dormir. — «On a mis le téléphone dans la cuisine ce soir.»
- 🟢 · ✅ e041-2: `interpretation` Attribue ses insomnies au stress du travail. — «Je pense que c'est le stress du boulot.»

### e044 (test, en, 267 chars, 22.7s)
- 🔴 · ✅ e044-1: `preference` Values consistency over actual language acquisition. — «It rewards me for showing up, not for learning.»
- 🟢 · ✅ e044-2: `experience` Struggles to form complete sentences in Spanish. — «I can actually speak: zero sentences.»
- 🟢 · ✅ e044-1: `opinion` Believes the app functions more like a game than a teacher. — «I'm starting to think this app is a game, not a teacher.»
- ⚪ · ➕ unmatched: `experience` Attempts to communicate daily activities in Spanish. — «I tried to tell Thomas what I did today in Spanish»
- 🟢 · ✅ e044-2: `preference` Maintains a twelve-day streak on Duolingo. — «Duolingo streak: 12 days.»
- 🟢 · ➕ unmatched: `experience` Manages to produce only a single phrase in Spanish. — «only managed 'yo como una manzana'.»

### e054 (test, en, 404 chars, 26.0s)
- 🔴 · ✅ e054-1: `preference` Values fairness in professional decisions. — «That's true and I hate it.»
- 🟢 · ✅ e054-1: `experience` Had a long talk with Thomas about Lyon tonight. — «Long talk with Thomas about Lyon tonight, the real one.»
- ⚪ · ➕ unmatched · ⚠️ misattributed? (Thomas is the teacher who would need a transfer): `opinion` Believes moving for a teacher involves significant bureaucratic hurdles. — «He explained that for a teacher, moving isn't just quitting: he'd have to ask for a 'mutation' to the Lyon académie, and with his points it could take years.»
- 🟢 · ➕ unmatched: `reasoning` Understands that Thomas's situation costs him more than it costs the user. — «He said 'I'm not saying no, I'm saying it costs me more than it costs you.'»
- 🔴 · ➕ unmatched · ⚠️ misattributed? (Thomas is the teacher who would need a transfer): `preference` Prefers stability over the option of unpaid leave and supply teaching. — «Or he'd have to take unpaid leave and do supply teaching.»
- ⚪ · ➕ unmatched: `experience` Observed that Thomas was calmer than last week. — «He was calmer than last week.»

### e062 (test, fr, 449 chars, 26.3s)
- 🟢 · ✅ e062-1: `experience` Marche en forêt de Fontainebleau avec Thomas. — «Grande randonnée en forêt de Fontainebleau avec Thomas»
- 🔴 · ➕ unmatched: `preference` Préfère marcher plutôt que de courir. — «On a marché, pas couru»
- 🟢 · ✅ e062-3: `opinion` Apprécie le silence et l'absence de discussion sur Lyon. — «On n'a pas parlé de Lyon une seule fois. C'était volontaire et c'était bien.»
- 🔴 · ➕ unmatched: `preference` Aime les pique-niques simples avec des sandwichs, des pommes et du thé. — «sandwichs comté-cornichons, pommes, thermos de thé»
- ⚪ · ➕ unmatched: `experience` Profite de l'odeur des champignons et des feuilles mouillées. — «une odeur de champignons et de feuilles mouillées»
- 🔴 · ✅ e062-3: `interpretation` Choisit volontairement de se détacher des soucis urbains pour se reconnecter à la nature. — «On n'a pas parlé de Lyon une seule fois. C'était volontaire et c'était bien.»

### e069 (test, mixed, 384 chars, 24.1s)
- 🟢 · ✅ e069-1: `experience` Pratique le tandem linguistique avec Mateo à Paris. — «Premier tandem d'espagnol tonight with Mateo, un mec de Valence qui veut améliorer son français.»
- 🟢 · ✅ e069-2: `preference` Préfère l'apprentissage linguistique en tandem aux applications comme Duolingo. — «This is SO much better than the app.»
- 🟢 · ✅ e069-1: `decision` Planifie de recommencer le tandem linguistique la semaine prochaine. — «On recommence la semaine prochaine.»
- ⚪ · ➕ unmatched: `experience` Se rend dans un café à Oberkampf pour rencontrer Mateo. — «On s'est retrouvés dans un café à Oberkampf»
- 🟢 · ➕ unmatched: `experience` Échange en espagnol et en français pendant une heure lors de la séance. — «45 min en espagnol, 45 min en français.»
- 🔴 · ➕ unmatched: `experience` Corrige gentiment les erreurs de Mateo pendant la séance. — «He corrected me gently»

### e071 (test, en, 186 chars, 13.4s)
- 🔴 · ✅ e071-1: `preference` Likes when teachers love their job. — «I love when he loves his job.»
- ⚪ · ➕ unmatched: `event` Observed Thomas making mushroom risotto and discussing his terminal class. — «Thomas made a mushroom risotto and talked about his terminale class for an hour.»
- 🔴 · ➕ unmatched: `event` Watched Thomas tear up after reading a student essay about the Commune. — «One of his students wrote an essay about the Commune that made him tear up.»

### e075 (test, fr, 553 chars, 25.1s)
- 🔴 · ✅ e075-4: `preference` Vise un salaire de 10 000 euros et un poste de lead. — «+10k de salaire ; un vrai poste de lead avec une équipe»
- 🟢 · ➕ unmatched: `value` Préfère une entreprise qui investit plutôt qu'une qui coupe. — «une boîte qui investit au lieu de couper»
- 🔴 · ➕ unmatched: `preference` Choisit Lyon pour sa proximité avec Marseille et Hugo. — «Marseille et Hugo à 1h40 de train»
- ❌ dropped (this memory was not kept: its quote is not in the entry): `value` Valorise le parcours de course et l'atelier de poterie. — «mon parcours de course ; l'atelier de poterie et Mireille»
- ⚪ · ➕ unmatched: `opinion` Doute de la possibilité de déménager rapidement. — «Thomas et sa mutation qui peut prendre des années»
- 🟢 · ✅ e075-1: `reasoning` Peut envisager de partir pour fuir le travail plutôt que pour avancer. — «partir peut-être pour fuir le boulot plutôt que pour aller vers quelque chose»
- 🕳️ missed e075-2: A 34 ans.

### e080 (test, fr, 137 chars, 11.9s)
- 🔴 · ➕ unmatched · ⚠️ misattributed? (Thomas came home exhausted from his school): `experience` Rentre épuisé du lycée de Montreuil après une réunion parents-profs qui a dégénéré. — «Thomas rentre épuisé du lycée de Montreuil, une réunion parents-profs qui a dégénéré.»
- ⚪ · ➕ unmatched: `experience` Consomme des œufs au plat après une soirée frustrante. — «On a mangé des œufs au plat devant une série nulle.»

### e090 (test, en, 366 chars, 18.1s)
- 🟢 · ✅ e090-1: `preference` Values that partners do not sacrifice anything. — «I said I didn't want him to sacrifice anything.»
- 🟢 · ➕ unmatched: `event` Had a heavy talk with Thomas about moving to Lyon. — «Heavy talk with Thomas tonight.»
- 🔴 · ➕ unmatched: `opinion` Thinks that couples sometimes sacrifice things. — «He said 'that's what couples do sometimes'.»
- ⚪ · ➕ unmatched: `experience` Went to bed without deciding anything. — «We went to bed without deciding anything.»
- 🟢 · ✅ e090-3: `interpretation` Reflects on the face Thomas made during the conversation. — «I keep thinking about the face he made.»

### e096 (test, fr, 55 chars, 9.1s)
- 🔴 · ➕ unmatched: `preference` Sensible à la pluie. — «Pluie, pluie, pluie.»
- ⚪ · ➕ unmatched: `experience` Perçoit le sol du métro comme une patinoire. — «Le sol du métro est une patinoire.»

### e101 (test, fr, 399 chars, 17.2s)
- 🟢 · ✅ e101-1: `event` Félicite Thomas à son anniversaire en lui offrant deux mugs bleus faits dans l'atelier. — «Je lui ai offert les deux mugs bleus de l'atelier.»
- ⚪ · ➕ unmatched: `event` Dîne avec Thomas au restaurant géorgien de la rue de la Fontaine-au-Roi. — «Dîner au restaurant géorgien de la rue de la Fontaine-au-Roi : khatchapouri, khinkalis, un vin orange très bizarre.»
- 🔴 · ➕ unmatched: `opinion` Évalue l'expérience de l'anniversaire comme belle. — «Il m'a dit « quelle que soit ta décision, cette année était belle ».»

### e104 (test, fr, 1605 chars, 30.8s)
- 🔴 · ✅ e104-1: `decision` Refuse l'offre d'Orsa pour garder son autonomie. — «Donc voilà ce que j'ai décidé : je refuse l'offre d'Orsa.»
- 🟢 · ✅ e104-4: `preference` Vise un emploi du temps incluant des vendredis libres pour la poterie et l'espagnol. — «Si je reste, je veux que ce soit un choix et pas une résignation.»
- 🟢 · ✅ e104-5: `reasoning` Considère que le temps libre est une alternative au salaire gelé. — «Si l'entreprise ne peut pas payer plus, elle peut me donner du temps.»
- 🟢 · ✅ e104-3: `experience` Sente une stagnation due aux coupes et à la pause de Boussole. — «Ce qui me pousse vers Lyon, honnêtement, c'est surtout ce qui ne va pas ici : les coupes, Boussole en pause, le salaire gelé, la sensation de stagner.»
- ❌ dropped (this memory was not kept: its quote is not in the entry): `opinion` Vaut mieux rester et négocier que partir pour fuir. — «Non.»
- 🟢 · ✅ e104-1: `event` Envoie un email à Julien avant de pouvoir changer d'avis. — «J'ai écrit le mail à Julien et je l'ai envoyé à 10h58, avant de pouvoir changer d'avis.»
- 🕳️ missed e104-2: Va proposer à Sophie de passer à 80 % avec les vendredis libres.

### e113 (test, en, 1774 chars, 35.1s)
- 🟢 · ✅ e113-1: `preference` Drinks matcha latte from Kissa café every day after 3pm. — «Every day I bought a matcha latte after 3pm, I woke up between 3:50 and 4:30.»
- 🟢 · ➕ unmatched: `preference` Slept until 6 or 7 on weekends when not at the office and did not go to Kissa. — «Every weekend, when I'm not at the office and don't go to Kissa, I slept until 6 or 7.»
- 🟢 · ✅ e113-2: `decision` Stopped drinking caffeine after 2pm starting last Thursday. — «So I stopped. No caffeine after 2pm, starting last Thursday.»
- 🟢 · ✅ e113-3: `experience` Slept straight through until 6:10, 6:40, and 6:25 for three consecutive nights after stopping caffeine. — «But the last three nights I slept straight through until 6:10, 6:40 and 6:25. Three nights in a row.»
- 🟢 · ✅ e113-1: `interpretation` Believes the cause of insomnia was a green drink with foam on top rather than work stress or the Lyon trip. — «The cause of my insomnia wasn't Lyon, it wasn't the budget cuts, it wasn't my soul. It was a green drink with foam on top.»
- ⚪ · ➕ unmatched: `experience` Had a headache and was grumpy in the onboarding workshop during the first two days of stopping caffeine. — «The first two days I had a headache and was grumpy in the onboarding workshop.»

### e114 (test, mixed, 145 chars, 12.9s)
- 🟢 · ✅ e114-1: `preference` Préfère éviter la caféine l'après-midi. — «plus de caféine l'après-midi.»
- ⚪ · ➕ unmatched: `experience` S'attend à ce que son déjeuner d'équipe soit annulé. — «Team lunch annulé, as usual.»
- 🔴 · ➕ unmatched: `experience` Réagit avec une expression de déception quand Bastien lui apporte un café. — «Il a fait une tête.»

### e115 (test, fr, 97 chars, 11.1s)
- 🟢 · ✅ e115-1: `preference` Remplace le matcha de 16h par une tisane verveine. — «Remplacé le matcha de 16h par une tisane verveine.»
- 🟢 · ✅ e115-2: `experience` Dort alors que les collègues se moquent de lui. — «Les collègues se moquent de moi. Je dors, moi.»

### e125 (test, mixed, 275 chars, 24.2s)
- 🟢 · ✅ e125-1: `experience` A dormi d'une traite pendant quatre jours. — «j'ai dormi d'une traite every single night.»
- 🔴 · ✅ e125-1: `preference` Préfère le matcha et se réveille à 4 heures du matin. — «No matcha, no 4am.»
- 🟢 · ✅ e125-2: `opinion` Associe le logo de Hugo à une roue et une vague. — «Hugo's logo already in my head : une roue, une vague.»
- 🔴 · ➕ unmatched: `event` A reçu un mot de Mme Benali expliquant qu'elle a mangé une olive. — «Mme Benali a laissé un mot : « elle a mangé une olive, désolée ».»
- ⚪ · ➕ unmatched: `experience` A voyagé à Marseille sous le soleil. — «Train back from Marseille. Four days of sun,»
- ⚪ · ➕ unmatched: `experience` A vu Pistache crier à la porte. — «Pistache was waiting by the door, screaming.»

### e130 (test, en, 354 chars, 21.8s)
- 🟢 · ✅ e130-1: `preference` Values real conversation over language learning apps. — «real conversation beats the app by miles.»
- 🟢 · ✅ e130-3: `event` Spent thirty minutes talking about families with a tandem partner. — «We talked for 30 minutes about our families, entirely in Spanish, and I only checked my phone once.»
- 🟢 · ✅ e130-1: `decision` Cancelled a Duolingo Super subscription. — «Came home and cancelled my Duolingo Super subscription.»
- 🔴 · ✅ e130-1 · ⚠️ misattributed? (Mateo is the one going back to Valencia): `reasoning` Feels sadness about a friend leaving for Valencia. — «I'm a bit sad for the owl but real conversation beats the app by miles.»
- 🟢 · ✅ e130-2: `decision` Plans to find another tandem partner. — «Need to find another tandem partner.»
- 🔴 · ✅ e130-3: `preference` Communicates primarily in Spanish with specific partners. — «entirely in Spanish»

### e132 (test, fr, 150 chars, 15.8s)
- 🟢 · ✅ e132-1: `preference` Dessine des roues et des vagues à côté de Thomas. — «J'ai dessiné des roues et des vagues à côté de lui.»
- ⚪ · ➕ unmatched: `experience` Permet à Pistache de s'asseoir sur ses travaux. — «Pistache s'est assise sur nos deux travaux.»
- 🔴 · ➕ unmatched: `value` Apprécie que Chat soit très équitable. — «Chat très équitable.»
- 🔴 · ➕ unmatched: `experience` Corrige des copies avec Thomas. — «Thomas corrige encore des copies.»

### e133 (test, en, 1669 chars, 24.8s)
- 🟢 · ➕ unmatched: `event` Negotiated a part-time work arrangement with Sophie. — «80%, four days a week, Fridays off, from January.»
- ❌ dropped (this memory was not kept: its quote is not in the entry): `value` Prioritizes having room to breathe over working harder. — «I explained it's not about working less hard but about having room to breathe.»
- 🔴 · ➕ unmatched: `event` Helped secure a contract extension for Noé. — «They found budget to extend his contract until June.»
- 🟢 · ✅ e133-3: `experience` Felt emotional relief after learning Noé would stay. — «I almost cried in the corridor.»
- 🔴 · ➕ unmatched: `preference` Prepares detailed documentation for client pitches. — «a one-page doc, my impact over the year (Boussole research, the onboarding test results, the critique sessions I started)»
- 🟢 · ➕ unmatched: `opinion` Believes time off is a cost-effective alternative to salary increases. — «which costs it less.»
- 🕳️ missed e133-1: Got a 80% schedule approved from January 4th, with Fridays off.
- 🕳️ missed e133-2: Keeps leading the design critique sessions.

### e137 (test, en, 301 chars, 23.3s)
- 🟢 · ✅ e137-3: `experience` Ran 10 km in the rain. — «Ran 10 km in the rain this morning along the canal.»
- 🟢 · ✅ e137-1: `experience` Felt a sharp pain on the outside of his left knee at km 7. — «Felt great until km 7, then a sharp pain on the outside of my left knee.»
- 🟢 · ✅ e137-2: `decision` Decided to stop running for at least a week. — «Decided: no running for at least a week.»
- 🟢 · ➕ unmatched: `preference` Plans to walk only, use ice, and stretch. — «Walking only. Ice and stretching.»
- 🟢 · ➕ unmatched: `opinion` Thinks Léa is a saint. — «Léa says (by text, on a Sunday morning, she's a saint).»
- 🟢 · ✅ e137-1: `interpretation` Suspects the pain is caused by the IT band. — «Probably the IT band, Léa says»

### e143 (test, en, 548 chars, 23.9s)
- 🟢 · ✅ e143-2: `opinion` Realizes rigid colleagues can be valuable partners. — «rigid on the surface isn't the same as closed.»
- 🟢 · ✅ e143-1: `experience` Had a productive three-hour session with Bastien. — «Today we paired for three hours on the onboarding components and it was the best working session I've had all year.»
- 🟢 · ➕ unmatched: `value` Appreciates colleagues who defend their work. — «He also defended my work in October when nobody else did.»
- 🟢 · ✅ e143-4: `reasoning` Understands that rules allow others to move fast safely. — «His 'rules' are actually there so people like me can move fast without breaking things»
- 🔴 · ✅ e143-3: `preference` Values clear communication in code libraries. — «he added my 6px radius to the library as a token, with my name in the description.»
- 🟢 · ✅ e143-1: `decision` Corrects previous assumptions about Bastien's personality. — «I was wrong about Bastien.»

### e145 (test, fr, 146 chars, 13.1s)
- 🔴 · ✅ e145-2: `preference` Dormit tard le matin même lors des jours fériés. — «Grasse mat jusqu'à 8h (!!).»
- 🟢 · ✅ e145-1: `preference` Travaille sur le logo de Hugo. — «moi je finis le logo de Hugo.»
- ⚪ · ➕ unmatched · ⚠️ misattributed? (Thomas is the one grading papers): `preference` Laisse dormir sa mascotte sur les copies. — «Pistache dort sur les copies, évidemment.»

### e148 (test, en, 318 chars, 19.1s)
- 🟢 · ✅ e148-1: `decision` Plans a two-week trip to Mexico City and Oaxaca in April. — «Mexico is happening.»
- ⚪ · ✅ e148-2: `preference` Values the opportunity to practice Spanish. — «Now my Spanish has a deadline.»
- 🟢 · ✅ e148-1: `decision` Booked flights for two people with a stopover in Madrid. — «We booked the flights before we could chicken out, 740 € each with a stopover in Madrid.»
- 🟢 · ✅ e148-2: `decision` Decided to find a new tandem before Mateo leaves. — «Need to find a new tandem before Mateo leaves.»
- 🟢 · ✅ e148-1: `decision` Made a decision with Thomas to travel. — «Decision made with Thomas tonight: Mexico is happening.»
