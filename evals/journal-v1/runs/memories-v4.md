# Memory extraction: qwen3.5-4b-q4_k_m/memories-v4

36 entries, 158 proposals, 0 errors, 17.8s per entry (max 38.3s).

| Measure | Result |
| --- | --- |
| Core memories found (recall) | 42/51 (82%) |
| … dev | 5/5 (100%) |
| … test | 37/46 (80%) |
| … fr | 15/21 (71%) |
| … en | 21/24 (88%) |
| … mixed | 6/6 (100%) |
| … long | 7/12 (58%) |
| Core memories found by an accurate statement (hand-graded) | 41/51 (80%) |
| Kept proposals: accurate (hand-graded) | 92/149 (62%) |
| Kept proposals: true but trivial | 30/149 (20%) |
| Kept proposals: wrong | 27/149 (18%) |
| Optional memories found | 23/35 (66%) |
| Dropped: quote not in the entry | 9/158 (6%) |
| Kept proposals grounded in a gold passage | 82/149 (55%) |
| Kind agrees with gold (grounded only) | 47/82 (57%) |
| Misattributed (trap fired) | 8/149 (5%) |
| Wrong language | 0/149 (0%) |
| First person or "the user" | 0/149 (0%) |
| Kept on entries with nothing to remember | 4 |

## Details

Hand grades: 🟢 accurate · ⚪ trivial · 🔴 wrong

✅ grounded in gold · ➕ not in gold (read it: extra or wrong) · 🕳️ missed core memory

### e001 (dev, fr, 391 chars, 25.8s)
- 🟢 · ✅ e001-1: `preference` Tient un journal tous les jours cette année. — «J'ai envie de tenir ce journal tous les jours cette année, au moins quelques lignes.»
- 🟢 · ✅ e001-2, e001-3: `value` Vise à arrêter de dire oui à tout au boulot. — «Objectifs flous : mieux dormir, reprendre la poterie, courir régulièrement, et arrêter de dire oui à tout au boulot.»
- ⚪ · ✅ e001-4: `experience` Observe que sa mascotte, Pistache, boude et refuse de la regarder. — «Pistache boude depuis qu'on est revenus de Bretagne, elle dort sur le pull de Thomas et refuse de me regarder.»
- 🟢 · ✅ e001-2, e001-3: `value` Planifie de reprendre la poterie. — «Objectifs flous : mieux dormir, reprendre la poterie, courir régulièrement, et arrêter de dire oui à tout au boulot.»
- 🟢 · ✅ e001-2, e001-3: `value` Planifie de courir régulièrement. — «Objectifs flous : mieux dormir, reprendre la poterie, courir régulièrement, et arrêter de dire oui à tout au boulot.»
- 🟢 · ✅ e001-2, e001-3: `value` Vise à mieux dormir. — «Objectifs flous : mieux dormir, reprendre la poterie, courir régulièrement, et arrêter de dire oui à tout au boulot.»

### e002 (dev, en, 127 chars, 5.8s)
- 🔴 · ➕ unmatched · ⚠️ misattributed? (Thomas grades essays): `preference` Grades essays on the kitchen table. — «Thomas is already grading his first batch of essays on the kitchen table, red pen and all.»

### e003 (dev, fr, 113 chars, 6.4s)
- ⚪ · ➕ unmatched · ⚠️ misattributed? (the cat knocked the basil over): `event` Regarde le basilic tomber de l'étagère. — «Pistache a encore fait tomber le basilic de l'étagère en me regardant droit dans les yeux.»

### e005 (dev, fr, 75 chars, 8.5s)
- 🟢 · ✅ e005-1: `experience` Se réveille à 4h10. — «Réveillée à 4h10.»
- 🔴 · ➕ unmatched: `preference` Note l'intérêt du plafond à cette heure-là. — «Le plafond est très intéressant à cette heure-là.»

### e010 (dev, fr, 213 chars, 14.2s)
- 🟢 · ✅ e010-1: `event` Raconte un message de recruteuse à Thomas pendant le dîner. — «J'ai raconté le message de la recruteuse à Thomas pendant le dîner»
- ⚪ · ➕ unmatched: `event` Écoute Thomas rire sur une blague concernant Lyon. — «il a rigolé : « Lyon ? Et tu ferais quoi, tu mangerais des quenelles tous les soirs ? »»
- 🔴 · ➕ unmatched: `preference` Choisit des sujets de discussion comme la cuisine, les séries et le sommeil. — «Pâtes au pesto, série, dodo.»

### e012 (test, mixed, 251 chars, 23.6s)
- 🔴 · ➕ unmatched: `preference` Préfère que les espacements soient des multiples de 4. — «Bastien, le nouveau lead design system, m'a expliqué pendant vingt minutes why every spacing must be a multiple of 4.»
- 🟢 · ✅ e012-1: `experience` A travaillé huit ans dans le design. — «Je suis designer depuis huit ans.»
- ⚪ · ➕ unmatched: `event` A bu une bière tiède le vendredi au bureau. — «Bref, j'ai bu une bière tiède et je suis rentrée.»
- 🟢 · ✅ e012-2: `opinion` Estime que les règles de Bastien sont évidentes. — «Genre, je sais, Bastien.»
- ⚪ · ➕ unmatched: `event` A rencontré Bastien, le nouveau lead design system. — «Bastien, le nouveau lead design system, m'a expliqué pendant vingt minutes why every spacing must be a multiple of 4.»
- ⚪ · ➕ unmatched: `event` Est rentrée au domicile après la réunion. — «Bref, j'ai bu une bière tiède et je suis rentrée.»

### e016 (test, fr, 278 chars, 16.0s)
- 🟢 · ➕ unmatched: `preference` Courut 8 km en 46 minutes. — «8 km en 46 minutes, trois tours du parc plus l'aller-retour.»
- 🟢 · ✅ e016-2: `experience` S'inscrit à une course de 10 km en octobre. — «Je veux m'inscrire à une course de 10 km en octobre, ça me ferait un objectif.»
- 🔴 · ➕ unmatched · ⚠️ misattributed? (other people did tai-chi): `preference` Préfère faire du tai-chi. — «Il y avait plein de gens qui faisaient du tai-chi près du temple de la Sibylle.»
- ⚪ · ➕ unmatched: `experience` A tenu les genoux pendant la course. — «Les genoux ont tenu.»
- 🕳️ missed e016-1: A couru 8 km en 46 minutes aux Buttes-Chaumont.

### e017 (test, en, 277 chars, 21.1s)
- 🟢 · ✅ e017-1: `preference` Values family connections by calling his brother Hugo. — «Called my brother Hugo tonight.»
- 🟢 · ➕ unmatched: `opinion` Thinks his brother's plan to open a bike repair shop is reasonable. — «He's been fixing bikes for friends in his garage forever, so it's not crazy.»
- 🟢 · ✅ e017-2: `experience` Worries that his mother will have a strong reaction to his brother's decision. — «Mum will freak out though.»
- 🟢 · ➕ unmatched: `interpretation` Perceives his brother's restlessness as a sign of a desire for change. — «He sounds restless.»
- ❌ dropped (this memory was not kept: its quote is not in the entry): `fact` Knows his brother works at the port authority in Marseille. — «He's been at the port authority in Marseille for six years.»
- ❌ dropped (this memory was not kept: its quote is not in the entry): `reasoning` Connects his brother's long history of repairing bikes to his potential future business. — «He's been fixing bikes for friends in his garage forever.»

### e018 (test, en, 259 chars, 18.3s)
- 🟢 · ✅ e018-4: `preference` Learns Spanish on Duolingo for ten minutes daily. — «Ten minutes a day.»
- ❌ dropped (this memory was not kept: its quote is not in the entry): `preference` Plans to visit Mexico next spring. — «Thomas and I keep talking about going to Mexico next spring.»
- 🟢 · ✅ e018-3: `preference` Believes the Duolingo app is sufficient for learning Spanish. — «Honestly I think this app might be all I need.»
- ⚪ · ➕ unmatched: `preference` Finds the owl mascot motivating. — «The little owl is weirdly motivating.»
- ❌ dropped (this memory was not kept: its quote is not in the entry): `preference` Talks with Thomas about future travel plans. — «Thomas and I keep talking about going to Mexico next spring.»
- 🟢 · ✅ e018-1: `preference` Starts learning Spanish in the morning. — «Started Spanish on Duolingo this morning!»
- 🕳️ missed e018-2: Talks with Thomas about going to Mexico next spring.

### e021 (test, fr, 1718 chars, 28.7s)
- ❌ dropped (this memory was not kept: its quote is not in the entry): `event` A assisté à une réunion d'entreprise où une coupe budgétaire de 20 % a été annoncée. — «Coupure budgétaire de 20 % sur l'ensemble des équipes produit et marketing.»
- ⚪ · ➕ unmatched: `preference` A compté les six fois où le CEO a utilisé le mot « sobriété ». — «Il a utilisé le mot « sobriété » au moins six fois. J'ai compté.»
- 🟢 · ✅ e021-3: `event` A appris que le contrat de Noé, le designer junior, ne sera pas renouvelé. — «Mais elle m'a dit, en me demandant de garder ça pour moi, que le contrat de Noé, notre designer junior en CDD, ne sera pas renouvelé en décembre.»
- 🟢 · ✅ e021-3: `value` A détesté la position de devoir garder pour soi la nouvelle concernant Noé. — «Je déteste cette position.»
- 🟢 · ➕ unmatched: `event` A passé l'après-midi à faire semblant de travailler sur les écrans de Boussole. — «J'ai passé l'après-midi à faire semblant de travailler sur les écrans de Boussole.»
- 🔴 · ✅ e021-5: `opinion` A estimé que Bastien avait raison de dire que la situation était une opportunité pour se concentrer sur l'essentiel. — «Bastien a dit très fort que c'était « une opportunité pour se concentrer sur l'essentiel », ce qui m'a un peu énervée.»
- 🕳️ missed e021-1: Son entreprise coupe 20 % du budget produit et marketing et gèle les embauches.
- 🕳️ missed e021-2: Son poste n'est pas menacé, d'après Sophie.

### e023 (test, en, 274 chars, 21.1s)
- 🟢 · ➕ unmatched: `preference` Proposes new button variants for onboarding despite library restrictions. — «Yes, that's why I'm proposing it??»
- 🟢 · ✅ e023-1: `opinion` Thinks Bastien is rigid and rules for the sake of rules. — «He's so rigid. Rules for the sake of rules.»
- 🔴 · ✅ e023-1: `decision` Decides not to enjoy working with Bastien. — «I don't think I'm going to enjoy working with him.»
- 🟢 · ✅ e023-2: `experience` Has Bastien reject a new button variant for the Boussole onboarding. — «Bastien rejected my new button variant for the Boussole onboarding because it 'doesn't exist in the library'.»
- ⚪ · ➕ unmatched: `reasoning` Connects Bastien's rejection to the requirement that the design must exist in the library. — «because it 'doesn't exist in the library'.»
- 🟢 · ➕ unmatched: `preference` Values flexibility in design proposals over strict adherence to existing libraries. — «Yes, that's why I'm proposing it??»

### e026 (test, mixed, 129 chars, 8.3s)
- ⚪ · ➕ unmatched: `preference` Mange sa salade en silence. — «J'ai mangé ma salade en silence.»
- 🟢 · ✅ e026-1: `experience` Écoute les rumeurs sur les licenciements pendant le déjeuner. — «everyone's talking about the cuts. Rumeurs partout, nobody knows anything.»

### e040 (test, en, 137 chars, 7.9s)
- 🟢 · ✅ e040-1: `preference` Drinks matcha latte at a tiny café. — «Afternoon matcha latte at Kissa, the tiny café downstairs from the office.»
- 🟢 · ➕ unmatched: `preference` Likes matcha latte over coffee. — «At least it's not coffee.»

### e041 (test, fr, 304 chars, 21.8s)
- 🟢 · ✅ e041-1: `experience` Se réveille entre 4h et 4h30 chaque nuit. — «Je me réveille toujours entre 4h et 4h30, et impossible de me rendormir.»
- 🟢 · ✅ e041-3: `preference` Place le téléphone dans la cuisine pour améliorer son sommeil. — «On a mis le téléphone dans la cuisine ce soir.»
- 🟢 · ✅ e041-2: `opinion` Attribue ses troubles du sommeil au stress professionnel. — «Je pense que c'est le stress du boulot.»
- 🟢 · ➕ unmatched: `experience` Lit des articles sur l'hygiène du sommeil. — «J'ai lu des trucs sur l'hygiène du sommeil»
- 🟢 · ✅ e041-4: `experience` Subit des nuits de plus en plus mauvaises. — «Les nuits sont de pire en pire.»
- 🟢 · ➕ unmatched: `preference` Adopte des mesures d'hygiène du sommeil comme l'absence d'écran une heure avant le coucher. — «pas d'écran une heure avant»

### e044 (test, en, 267 chars, 18.5s)
- 🔴 · ✅ e044-1: `preference` Values consistency over actual language acquisition in Duolingo. — «It rewards me for showing up, not for learning.»
- 🟢 · ➕ unmatched: `experience` Managed to say only one sentence in Spanish despite a twelve-day streak. — «I tried to tell Thomas what I did today in Spanish and only managed 'yo como una manzana'.»
- 🟢 · ✅ e044-1: `opinion` Believes the app functions more as a game than a teacher. — «I'm starting to think this app is a game, not a teacher.»
- 🟢 · ✅ e044-2: `experience` Has maintained a twelve-day streak on Duolingo. — «Duolingo streak: 12 days.»
- ⚪ · ➕ unmatched: `experience` Attempted to communicate daily activities in Spanish to Thomas. — «I tried to tell Thomas what I did today in Spanish»

### e054 (test, en, 404 chars, 20.2s)
- 🔴 · ✅ e054-1: `preference` Hates the idea that moving jobs costs more than staying put. — «I hate it.»
- 🟢 · ✅ e054-1: `experience` Had a long talk with Thomas about Lyon. — «Long talk with Thomas about Lyon tonight, the real one.»
- ⚪ · ➕ unmatched: `opinion` Thinks Thomas is calmer than last week. — «He was calmer than last week.»
- ⚪ · ➕ unmatched · ⚠️ misattributed? (Thomas is the teacher who would need a transfer): `reasoning` Understands that a teacher must ask for a mutation to move academies. — «He explained that for a teacher, moving isn't just quitting: he'd have to ask for a 'mutation' to the Lyon académie»
- ⚪ · ➕ unmatched: `fact` Knows that moving could take years depending on points. — «and with his points it could take years.»
- ⚪ · ➕ unmatched · ⚠️ misattributed? (Thomas is the teacher who would need a transfer): `fact` Knows that moving could require unpaid leave and supply teaching. — «Or he'd have to take unpaid leave and do supply teaching.»

### e062 (test, fr, 449 chars, 25.2s)
- 🟢 · ✅ e062-1: `experience` Marche en forêt de Fontainebleau avec Thomas. — «Grande randonnée en forêt de Fontainebleau avec Thomas : 14 km autour des gorges d'Apremont.»
- 🔴 · ✅ e062-2: `preference` Préfère marcher plutôt que de courir. — «On a marché, pas couru (Thomas dit que la course c'est « mon truc à moi »).»
- 🟢 · ✅ e062-3: `value` Valorise le silence et l'absence de discussions sur Lyon. — «On n'a pas parlé de Lyon une seule fois. C'était volontaire et c'était bien.»
- ⚪ · ➕ unmatched: `experience` Profite de pique-niques simples avec des sandwichs comté-cornichons. — «On a pique-niqué sur un gros rocher plat : sandwichs comté-cornichons, pommes, thermos de thé.»
- ❌ dropped (this memory was not kept: its quote is not in the entry): `experience` Perçoit l'odeur des champignons et des feuilles mouillées dans la forêt. — «Une odeur de champignons et de feuilles mouillées.»
- ❌ dropped (this memory was not kept: its quote is not in the entry): `experience` Observe des grimpeurs avec leurs crash pads. — «Des rochers partout, des grimpeurs avec leurs crash pads.»

### e069 (test, mixed, 384 chars, 22.5s)
- 🟢 · ✅ e069-1: `experience` Pratique le tandem linguistique avec Mateo à Paris. — «Premier tandem d'espagnol tonight with Mateo, un mec de Valence qui veut améliorer son français.»
- 🟢 · ✅ e069-2: `preference` Préfère l'apprentissage linguistique en tandem aux applications comme Duolingo. — «This is SO much better than the app.»
- 🟢 · ✅ e069-1: `decision` Planifie de recommencer le tandem linguistique la semaine prochaine. — «On recommence la semaine prochaine.»
- ⚪ · ➕ unmatched: `experience` Profite d'échanges équilibrés de 45 minutes en espagnol et 45 minutes en français. — «45 min en espagnol, 45 min en français.»
- 🟢 · ➕ unmatched: `experience` Corrige gentiment les erreurs de son partenaire de tandem. — «He corrected me gently, I corrected his « je suis excité » (lol).»
- ⚪ · ➕ unmatched: `experience` Se rend dans un café à Oberkampf pour rencontrer son partenaire. — «On s'est retrouvés dans un café à Oberkampf»

### e071 (test, en, 186 chars, 11.9s)
- 🔴 · ✅ e071-1: `preference` Appreciates when teachers love their job. — «I love when he loves his job.»
- ⚪ · ➕ unmatched: `event` Listened to Thomas talk about his terminale class for an hour. — «Thomas made a mushroom risotto and talked about his terminale class for an hour.»
- 🔴 · ➕ unmatched · ⚠️ misattributed? (Thomas cooked and teaches a terminale class): `event` Was moved by a student's essay about the Commune. — «One of his students wrote an essay about the Commune that made him tear up.»

### e075 (test, fr, 553 chars, 19.3s)
- 🟢 · ✅ e075-4: `preference` Préfère un poste de lead avec une équipe et une boîte qui investit. — «un vrai poste de lead avec une équipe ; une boîte qui investit au lieu de couper»
- 🔴 · ✅ e075-4: `preference` Vise un salaire de plus de 10 000 euros. — «+10k de salaire»
- 🟢 · ➕ unmatched: `preference` Vise des loyers plus bas. — «des loyers plus bas (en théorie)»
- ⚪ · ➕ unmatched: `preference` Vise la Croix-Rousse. — «la Croix-Rousse»
- 🔴 · ➕ unmatched: `preference` Vise Marseille et Hugo. — «Marseille et Hugo à 1h40 de train»
- 🔴 · ➕ unmatched: `preference` Préfère Léa. — «Léa part de toute façon»
- 🕳️ missed e075-1: Craint de partir à Lyon pour fuir le travail plutôt que pour aller vers quelque chose ; c'est ce qui la dérange le plus.
- 🕳️ missed e075-2: A 34 ans.

### e080 (test, fr, 137 chars, 10.0s)
- 🔴 · ➕ unmatched · ⚠️ misattributed? (Thomas came home exhausted from his school): `experience` Rentre épuisé du lycée après une réunion parents-professeurs qui a dégénéré. — «Thomas rentre épuisé du lycée de Montreuil, une réunion parents-profs qui a dégénéré.»
- ⚪ · ➕ unmatched: `preference` Consomme des œufs au plat après une journée difficile. — «On a mangé des œufs au plat devant une série nulle.»

### e090 (test, en, 366 chars, 15.9s)
- 🟢 · ✅ e090-1: `preference` Values that a partner does not sacrifice anything. — «I said I didn't want him to sacrifice anything.»
- 🟢 · ➕ unmatched: `event` Had a heavy talk with Thomas about moving to Lyon. — «Heavy talk with Thomas tonight.»
- 🔴 · ➕ unmatched: `opinion` Believes that couples sometimes sacrifice things. — «He said 'that's what couples do sometimes'.»
- ⚪ · ➕ unmatched: `experience` Went to bed without deciding anything on the move. — «We went to bed without deciding anything.»
- 🟢 · ✅ e090-3: `interpretation` Reflects on the emotional expression Thomas showed during the discussion. — «I keep thinking about the face he made.»

### e096 (test, fr, 55 chars, 2.7s)

### e101 (test, fr, 399 chars, 15.0s)
- 🟢 · ✅ e101-1: `event` Félicite Thomas à son anniversaire en lui offrant des mugs qu'il a reconnus comme étant faits par l'utilisateur. — «Je lui ai offert les deux mugs bleus de l'atelier.»
- ⚪ · ➕ unmatched: `event` Dîne avec Thomas au restaurant géorgien de la rue de la Fontaine-au-Roi. — «Dîner au restaurant géorgien de la rue de la Fontaine-au-Roi : khatchapouri, khinkalis, un vin orange très bizarre.»
- 🔴 · ➕ unmatched: `opinion` Évalue positivement l'année passée en citant les paroles de Thomas sur sa beauté. — «Il m'a dit « quelle que soit ta décision, cette année était belle ».»

### e104 (test, fr, 1605 chars, 27.1s)
- 🟢 · ✅ e104-1: `decision` Refuse l'offre d'Orsa pour garder un choix. — «Donc voilà ce que j'ai décidé : je refuse l'offre d'Orsa.»
- 🟢 · ✅ e104-5: `preference` Préfère échanger une augmentation pour plus de temps libre. — «Si l'entreprise ne peut pas payer plus, elle peut me donner du temps.»
- 🟢 · ➕ unmatched: `value` Vale le temps pour la poterie, l'espagnol et les projets personnels. — «pour avoir du temps pour la poterie, l'espagnol et peut-être des projets perso.»
- 🟢 · ✅ e104-4: `reasoning` Considère que rester sans changement serait une résignation. — «Si je reste, je veux que ce soit un choix et pas une résignation.»
- 🟢 · ✅ e104-3: `experience` S'est sentie poussée vers Lyon par les problèmes locaux. — «Ce qui me pousse vers Lyon, honnêtement, c'est surtout ce qui ne va pas ici»
- 🟢 · ✅ e104-1: `event` Envoie un email à Julien avant de changer d'avis. — «J'ai écrit le mail à Julien et je l'ai envoyé à 10h58, avant de pouvoir changer d'avis.»
- 🕳️ missed e104-2: Va proposer à Sophie de passer à 80 % avec les vendredis libres.

### e113 (test, en, 1774 chars, 38.3s)
- 🟢 · ✅ e113-1: `preference` Drinks matcha latte from Kissa café every day after 3pm. — «Every day I bought a matcha latte after 3pm, I woke up between 3:50 and 4:30.»
- 🟢 · ➕ unmatched: `preference` Slept until 6 or 7 on weekends when not at the office and did not visit Kissa. — «Every weekend, when I'm not at the office and don't go to Kissa, I slept until 6 or 7.»
- 🟢 · ✅ e113-2: `decision` Stopped consuming caffeine after 2pm starting last Thursday. — «So I stopped. No caffeine after 2pm, starting last Thursday.»
- 🟢 · ✅ e113-3: `experience` Slept straight through until 6:10, 6:40, and 6:25 for three consecutive nights after stopping caffeine. — «But the last three nights I slept straight through until 6:10, 6:40 and 6:25. Three nights in a row.»
- 🟢 · ✅ e113-1: `opinion` Believes the cause of insomnia was a green drink with foam on top rather than work stress or budget cuts. — «The cause of my insomnia wasn't Lyon, it wasn't the budget cuts, it wasn't my soul. It was a green drink with foam on top.»
- ⚪ · ➕ unmatched: `experience` Had a headache and was grumpy during the onboarding workshop for the first two days after stopping caffeine. — «The first two days I had a headache and was grumpy in the onboarding workshop.»

### e114 (test, mixed, 145 chars, 14.6s)
- 🟢 · ✅ e114-1: `preference` Préfère éviter la caféine l'après-midi. — «plus de caféine l'après-midi.»
- ⚪ · ➕ unmatched: `experience` S'attend à ce que son déjeuner d'équipe soit annulé. — «Team lunch annulé, as usual.»
- 🔴 · ➕ unmatched: `experience` Réagit avec une expression de déception quand Bastien lui apporte un café. — «Il a fait une tête.»

### e115 (test, fr, 97 chars, 10.6s)
- 🟢 · ✅ e115-1: `preference` Remplace le matcha de 16h par une tisane verveine. — «Remplacé le matcha de 16h par une tisane verveine.»
- 🟢 · ✅ e115-2: `experience` Dort alors que les collègues se moquent de lui. — «Les collègues se moquent de moi. Je dors, moi.»

### e125 (test, mixed, 275 chars, 25.6s)
- 🟢 · ✅ e125-1: `experience` A dormi d'une traite pendant quatre jours sans matcha ni réveil à 4 heures. — «j'ai dormi d'une traite every single night. No matcha, no 4am.»
- 🔴 · ➕ unmatched: `preference` Aime le pistache. — «Pistache was waiting by the door, screaming.»
- 🔴 · ➕ unmatched: `experience` A vu un mot laissé par Mme Benali expliquant qu'elle avait mangé une olive. — «Mme Benali a laissé un mot : « elle a mangé une olive, désolée ».»
- 🟢 · ✅ e125-2: `idea` A associé le logo de Hugo à une roue et une vague. — «Hugo's logo already in my head : une roue, une vague.»
- ⚪ · ➕ unmatched: `experience` A voyagé en train depuis Marseille après quatre jours de soleil. — «Train back from Marseille. Four days of sun,»
- 🔴 · ✅ e125-1: `interpretation` A probablement ressenti une fatigue extrême ou un besoin de repos intense après une période de chaleur. — «Four days of sun, et j'ai dormi d'une traite every single night.»

### e130 (test, en, 354 chars, 22.8s)
- 🟢 · ✅ e130-1: `preference` Values real conversation over language learning apps. — «real conversation beats the app by miles.»
- 🔴 · ✅ e130-3: `event` Spent an hour in Spanish with a tandem partner without checking a phone. — «We talked for 30 minutes about our families, entirely in Spanish, and I only checked my phone once.»
- 🟢 · ✅ e130-1: `decision` Cancelled a Duolingo Super subscription after a meaningful conversation. — «Came home and cancelled my Duolingo Super subscription.»
- 🟢 · ➕ unmatched: `event` Learned that a tandem partner is returning to Valencia permanently. — «Mateo goes back to Valencia for good in mid-December.»
- 🟢 · ✅ e130-2: `decision` Plans to find a new tandem partner. — «Need to find another tandem partner.»
- 🔴 · ➕ unmatched: `preference` Feels a bit sad about the loss of the current tandem partner. — «I'm a bit sad for the owl»

### e132 (test, fr, 150 chars, 14.7s)
- 🟢 · ✅ e132-1: `preference` Dessine des roues et des vagues à côté de Thomas. — «J'ai dessiné des roues et des vagues à côté de lui.»
- ⚪ · ➕ unmatched: `experience` Permet à Pistache de s'asseoir sur ses travaux. — «Pistache s'est assise sur nos deux travaux.»
- 🔴 · ➕ unmatched: `value` Apprécie l'équité de Chat. — «Chat très équitable.»
- 🔴 · ➕ unmatched: `experience` Corrige des copies avec Thomas. — «Thomas corrige encore des copies.»

### e133 (test, en, 1669 chars, 25.9s)
- 🟢 · ✅ e133-5: `preference` Values having room to breathe by working part-time. — «I explained it's not about working less hard but about having room to breathe»
- 🟢 · ➕ unmatched: `decision` Decided to negotiate a part-time schedule with reduced salary. — «Then I asked: 80%, four days a week, Fridays off, from January. Lower salary, of course, prorated.»
- 🟢 · ➕ unmatched: `experience` Felt nervous enough to rewrite a single sentence nine times. — «I was so nervous I'd rewritten the sentence nine times.»
- ❌ dropped (this memory was not kept: its quote is not in the entry): `value` Prioritizes keeping junior staff members like Noé. — «She also used the moment to fight for Noé, arguing that the design team couldn't lose its junior while a senior was going part-time.»
- 🟢 · ✅ e133-3: `experience` Almost cried in the corridor after learning Noé would stay. — «I almost cried in the corridor.»
- 🟢 · ✅ e133-3: `interpretation` Kept a secret about Noé's situation on their chest since September. — «That secret had been sitting on my chest since September.»
- 🕳️ missed e133-1: Got a 80% schedule approved from January 4th, with Fridays off.
- 🕳️ missed e133-2: Keeps leading the design critique sessions.

### e137 (test, en, 301 chars, 20.1s)
- 🟢 · ✅ e137-3: `experience` Ran 10 km in the rain. — «Ran 10 km in the rain this morning along the canal.»
- 🟢 · ✅ e137-1: `experience` Felt a sharp pain on the outside of the left knee at km 7. — «Felt great until km 7, then a sharp pain on the outside of my left knee.»
- 🟢 · ✅ e137-2: `decision` Decided to stop running for at least a week. — «Decided: no running for at least a week.»
- 🟢 · ➕ unmatched: `preference` Prefers walking over running during recovery. — «Walking only.»
- 🟢 · ➕ unmatched: `opinion` Thinks Léa is a saint for texting advice on a Sunday morning. — «Léa says (by text, on a Sunday morning, she's a saint).»
- 🟢 · ➕ unmatched: `preference` Plans to use ice and stretching for the injury. — «Ice and stretching.»

### e143 (test, en, 548 chars, 22.3s)
- 🟢 · ✅ e143-2: `opinion` Realizes rigid colleagues can be flexible when given a reason. — «rigid on the surface isn't the same as closed.»
- 🟢 · ✅ e143-1: `experience` Had the best working session of the year with a colleague. — «it was the best working session I've had all year.»
- 🟢 · ➕ unmatched: `value` Appreciates colleagues who defend their work. — «He also defended my work in October when nobody else did.»
- 🟢 · ✅ e143-4: `preference` Values clear rules that allow fast movement without breaking things. — «His 'rules' are actually there so people like me can move fast without breaking things»
- 🟢 · ✅ e143-1: `decision` Revises the initial assessment of a colleague from rigid to enjoyable to work with. — «I was wrong about Bastien.»
- 🟢 · ✅ e143-2: `reasoning` Understands that surface rigidity does not equate to being closed. — «Lesson: rigid on the surface isn't the same as closed.»

### e145 (test, fr, 146 chars, 12.6s)
- 🔴 · ✅ e145-2: `preference` Préfère travailler tard le matin. — «Grasse mat jusqu'à 8h (!!).»
- 🟢 · ✅ e145-1: `decision` Finit le logo de Hugo. — «moi je finis le logo de Hugo.»
- ⚪ · ➕ unmatched · ⚠️ misattributed? (Thomas is the one grading papers): `preference` Laisse dormir sa mascotte sur les copies. — «Pistache dort sur les copies, évidemment.»

### e148 (test, en, 318 chars, 17.1s)
- 🟢 · ✅ e148-1: `decision` Plans a two-week trip to Mexico City and Oaxaca in April. — «Mexico is happening.»
- ⚪ · ✅ e148-2: `preference` Values the opportunity to practice Spanish. — «Now my Spanish has a deadline.»
- 🟢 · ✅ e148-1: `decision` Booked flights for two people with a stopover in Madrid. — «We booked the flights before we could chicken out, 740 € each with a stopover in Madrid.»
- 🟢 · ✅ e148-2: `preference` Needs to find a new tandem before Mateo leaves. — «Need to find a new tandem before Mateo leaves.»
- ❌ dropped (this memory was not kept: its quote is not in the entry): `decision` Decided to travel with Thomas. — «Decision made with Thomas tonight.»
