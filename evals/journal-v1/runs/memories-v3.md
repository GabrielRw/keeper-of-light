# Memory extraction: qwen3.5-4b-q4_k_m/memories-v3

36 entries, 152 proposals, 0 errors, 16.0s per entry (max 31.7s).

| Measure | Result |
| --- | --- |
| Core memories found (recall) | 44/51 (86%) |
| … dev | 5/5 (100%) |
| … test | 39/46 (85%) |
| … fr | 17/21 (81%) |
| … en | 21/24 (88%) |
| … mixed | 6/6 (100%) |
| … long | 8/12 (67%) |
| Core memories found by an accurate statement (hand-graded) | 44/51 (86%) |
| Kept proposals: accurate (hand-graded) | 89/150 (59%) |
| Kept proposals: true but trivial | 31/150 (21%) |
| Kept proposals: wrong | 30/150 (20%) |
| Optional memories found | 23/35 (66%) |
| Dropped: quote not in the entry | 2/152 (1%) |
| Kept proposals grounded in a gold passage | 82/150 (55%) |
| Kind agrees with gold (grounded only) | 43/82 (52%) |
| Misattributed (trap fired) | 5/150 (3%) |
| Wrong language | 33/150 (22%) |
| First person or "the user" | 0/150 (0%) |
| Kept on entries with nothing to remember | 4 |

## Details

Hand grades: 🟢 accurate · ⚪ trivial · 🔴 wrong

✅ grounded in gold · ➕ not in gold (read it: extra or wrong) · 🕳️ missed core memory

### e001 (dev, fr, 391 chars, 22.7s)
- 🟢 · ✅ e001-1: `preference` Tient un journal tous les jours cette année. — «J'ai envie de tenir ce journal tous les jours cette année, au moins quelques lignes.»
- 🟢 · ✅ e001-2, e001-3: `value` Veut arrêter de dire oui à tout au boulot. — «Objectifs flous : mieux dormir, reprendre la poterie, courir régulièrement, et arrêter de dire oui à tout au boulot.»
- 🟢 · ✅ e001-2, e001-3: `experience` A des objectifs flous pour mieux dormir et reprendre la poterie. — «Objectifs flous : mieux dormir, reprendre la poterie, courir régulièrement, et arrêter de dire oui à tout au boulot.»
- ⚪ · ✅ e001-4: `experience` A un pistache qui boude et refuse de la regarder. — «Pistache boude depuis qu'on est revenus de Bretagne, elle dort sur le pull de Thomas et refuse de me regarder.»
- ⚪ · ➕ unmatched: `event` A commencé un nouveau carnet numérique. — «Première entrée dans ce nouveau carnet (enfin, cette app).»
- 🟢 · ✅ e001-2, e001-3: `experience` A des objectifs flous pour courir régulièrement. — «Objectifs flous : mieux dormir, reprendre la poterie, courir régulièrement, et arrêter de dire oui à tout au boulot.»

### e002 (dev, en, 127 chars, 5.1s)
- 🔴 · ➕ unmatched · ⚠️ misattributed? (Thomas grades essays): `preference` Grades essays on the kitchen table. — «Thomas is already grading his first batch of essays on the kitchen table, red pen and all.»

### e003 (dev, fr, 113 chars, 5.5s)
- ⚪ · ➕ unmatched: `experience` Regarde le chat Pistache tomber le basilic. — «Pistache a encore fait tomber le basilic de l'étagère en me regardant droit dans les yeux.»

### e005 (dev, fr, 75 chars, 7.3s)
- 🟢 · ✅ e005-1: `experience` Se réveille à 4h10. — «Réveillée à 4h10.»
- 🔴 · ➕ unmatched: `preference` Trouve le plafond intéressant à 4h10. — «Le plafond est très intéressant à cette heure-là.»

### e010 (dev, fr, 213 chars, 12.2s)
- 🟢 · ✅ e010-1: `experience` Raconte un message de recruteuse à Thomas pendant le dîner. — «J'ai raconté le message de la recruteuse à Thomas pendant le dîner»
- ⚪ · ➕ unmatched: `experience` Écoute Thomas rire sur une blague concernant Lyon. — «il a rigolé : « Lyon ? Et tu ferais quoi, tu mangerais des quenelles tous les soirs ? »»
- 🔴 · ➕ unmatched: `preference` Choisit des sujets de discussion comme la cuisine, les séries et le sommeil. — «Pâtes au pesto, série, dodo.»

### e012 (test, mixed, 251 chars, 16.2s)
- 🔴 · ➕ unmatched: `preference` Préfère que les espacements soient des multiples de 4. — «why every spacing must be a multiple of 4.»
- 🟢 · ✅ e012-1: `experience` A travaillé huit ans dans le design. — «Je suis designer depuis huit ans.»
- ⚪ · ➕ unmatched: `event` A bu une bière tiède le vendredi. — «j'ai bu une bière tiède»
- ⚪ · ➕ unmatched: `event` A rencontré Bastien, le nouveau lead design system. — «Bastien, le nouveau lead design system»
- ⚪ · ➕ unmatched: `experience` A passé vingt minutes à écouter Bastien. — «m'a expliqué pendant vingt minutes»
- ⚪ · ➕ unmatched: `experience` A fini son travail et est rentrée. — «je suis rentrée.»

### e016 (test, fr, 278 chars, 12.0s)
- 🟢 · ✅ e016-1: `preference` Couru 8 km en 46 minutes ce matin. — «Course ce matin aux Buttes-Chaumont : 8 km en 46 minutes, trois tours du parc plus l'aller-retour.»
- ⚪ · ➕ unmatched: `experience` A réussi à tenir ses genoux pendant la course. — «Les genoux ont tenu.»
- 🟢 · ✅ e016-2: `decision` Voulu s'inscrire à une course de 10 km en octobre. — «Je veux m'inscrire à une course de 10 km en octobre, ça me ferait un objectif.»

### e017 (test, en, 277 chars, 16.1s)
- 🟢 · ➕ unmatched · 🌐 fr: `opinion` Pense que son frère Hugo est sur le point de quitter son travail. — «He's been at the port authority in Marseille for six years and says he's thinking of quitting to open a bike repair shop.»
- 🔴 · ➕ unmatched · ⚠️ misattributed? (Hugo works at the port and wants to open a bike shop) · 🌐 fr: `preference` Aime réparer des vélos pour des amis dans son garage. — «He's been fixing bikes for friends in his garage forever, so it's not crazy.»
- 🟢 · ✅ e017-2 · 🌐 fr: `value` S'attend à ce que sa mère réagisse avec colère. — «Mum will freak out though.»
- 🟢 · ✅ e017-1 · 🌐 fr: `experience` A appelé son frère Hugo la nuit dernière. — «Called my brother Hugo tonight.»
- 🟢 · ➕ unmatched · 🌐 fr: `interpretation` Considère que le projet de son frère est plausible. — «so it's not crazy.»

### e018 (test, en, 259 chars, 12.8s)
- 🟢 · ✅ e018-4 · 🌐 fr: `preference` Apprend l'espagnol sur Duolingo pendant dix minutes par jour. — «Ten minutes a day.»
- 🟢 · ✅ e018-2 · 🌐 fr: `decision` Planifie un voyage au Mexique au printemps prochain. — «Thomas and I keep talking about going to Mexico next spring»
- ⚪ · ➕ unmatched · 🌐 fr: `preference` Est motivé par l'animal virtuel de l'application. — «The little owl is weirdly motivating.»
- 🟢 · ✅ e018-3 · 🌐 fr: `opinion` Croit que l'application est suffisante pour ses besoins. — «Honestly I think this app might be all I need.»
- 🕳️ missed e018-1: Started learning Spanish on Duolingo.

### e021 (test, fr, 1718 chars, 24.5s)
- ⚪ · ➕ unmatched: `preference` Compte les occurrences du mot sobriété prononcé par le CEO. — «Il a utilisé le mot « sobriété » au moins six fois. J'ai compté.»
- 🟢 · ✅ e021-5: `experience` Se sent énervée par l'attitude de Bastien face à la coupe budgétaire. — «Bastien a dit très fort que c'était « une opportunité pour se concentrer sur l'essentiel », ce qui m'a un peu énervée.»
- 🟢 · ➕ unmatched: `experience` Éprouve de la difficulté à se concentrer sur son travail en raison de l'ambiance tendue. — «Impossible de me concentrer.»
- 🟢 · ➕ unmatched: `decision` Se dit prête à regarder Noé dans les yeux tous les jours en sachant que son contrat ne sera pas renouvelé. — «Je vais devoir le regarder dans les yeux tous les jours en sachant ça.»
- 🟢 · ✅ e021-3: `value` Déteste la position de devoir garder un secret concernant le licenciement de Noé. — «Je déteste cette position.»
- 🟢 · ✅ e021-4: `opinion` Doute que le projet Boussole survivra à la situation actuelle. — «Je me demande si le projet va survivre à tout ça, vu qu'il ne rapporte rien pour l'instant.»
- 🕳️ missed e021-1: Son entreprise coupe 20 % du budget produit et marketing et gèle les embauches.
- 🕳️ missed e021-2: Son poste n'est pas menacé, d'après Sophie.

### e023 (test, en, 274 chars, 10.6s)
- ⚪ · ➕ unmatched · 🌐 fr: `preference` Propose des boutons nouveaux pour des raisons de design. — «Yes, that's why I'm proposing it??»
- 🟢 · ✅ e023-1 · 🌐 fr: `opinion` Critique les collègues pour leur rigidité et leur application des règles. — «He's so rigid. Rules for the sake of rules.»
- 🟢 · ✅ e023-1 · 🌐 fr: `decision` Anticipe une difficulté future dans le travail avec un collègue. — «I don't think I'm going to enjoy working with him.»

### e026 (test, mixed, 129 chars, 6.6s)
- ⚪ · ➕ unmatched: `preference` Mange sa salade en silence. — «J'ai mangé ma salade en silence.»
- ⚪ · ➕ unmatched: `experience` Écoute les rumeurs sur les coupes. — «Rumeurs partout, nobody knows anything.»
- 🟢 · ✅ e026-1: `opinion` Perçoit l'ambiance de l'équipe comme tendue. — «everyone's talking about the cuts.»

### e040 (test, en, 137 chars, 1.9s)
- 🕳️ missed e040-1: Drinks an afternoon matcha latte at Kissa, below the office; the favourite ten minutes of the day.

### e041 (test, fr, 304 chars, 19.0s)
- 🟢 · ✅ e041-1: `experience` Se réveille entre 4h et 4h30 chaque nuit. — «Je me réveille toujours entre 4h et 4h30, et impossible de me rendormir.»
- 🟢 · ✅ e041-3: `preference` Place le téléphone dans la cuisine pour améliorer son sommeil. — «On a mis le téléphone dans la cuisine ce soir.»
- 🟢 · ✅ e041-2: `opinion` Attribue ses troubles du sommeil au stress professionnel. — «Je pense que c'est le stress du boulot.»
- 🟢 · ➕ unmatched: `experience` Lit des articles sur l'hygiène du sommeil. — «J'ai lu des trucs sur l'hygiène du sommeil»
- 🟢 · ➕ unmatched: `experience` Veut éviter les écrans une heure avant de dormir. — «pas d'écran une heure avant»
- 🟢 · ➕ unmatched: `experience` Veut maintenir sa chambre à 18 degrés. — «chambre à 18°»

### e044 (test, en, 267 chars, 19.9s)
- 🟢 · ✅ e044-1 · 🌐 fr: `preference` Considère que l'application Duolingo est un jeu plutôt qu'un véritable professeur. — «I'm starting to think this app is a game, not a teacher.»
- 🟢 · ➕ unmatched · 🌐 fr: `experience` A réussi à dire une seule phrase en espagnol, 'yo como una manzana', pour raconter ses activités à Thomas. — «I tried to tell Thomas what I did today in Spanish and only managed 'yo como una manzana'.»
- 🔴 · ✅ e044-2 · 🌐 fr: `preference` Vale l'effort de maintenir une série de 12 jours sur Duolingo. — «Duolingo streak: 12 days.»
- 🟢 · ✅ e044-1 · 🌐 fr: `opinion` Croit que l'application récompense l'assiduité plutôt que l'apprentissage réel. — «It rewards me for showing up, not for learning.»
- ⚪ · ➕ unmatched · 🌐 fr: `experience` A tenté de parler espagnol avec Thomas pour décrire sa journée. — «I tried to tell Thomas what I did today in Spanish»

### e054 (test, en, 404 chars, 21.4s)
- 🔴 · ✅ e054-1: `preference` Hates the idea that moving jobs costs more than staying put. — «I hate it.»
- 🟢 · ✅ e054-1: `experience` Spent a long talk with Thomas about Lyon. — «Long talk with Thomas about Lyon tonight, the real one.»
- ⚪ · ➕ unmatched · ⚠️ misattributed? (Thomas is the teacher who would need a transfer): `opinion` Believes a teacher's move requires a formal mutation or unpaid leave. — «He explained that for a teacher, moving isn't just quitting: he'd have to ask for a 'mutation' to the Lyon académie, and with his points it could take years. Or he'd have to take unpaid leave and do supply teaching.»
- 🔴 · ➕ unmatched: `reasoning` Understands Thomas's point that the cost of moving outweighs the benefit. — «He said 'I'm not saying no, I'm saying it costs me more than it costs you.'»
- ⚪ · ➕ unmatched: `experience` Observed that Thomas was calmer than the previous week. — «He was calmer than last week.»
- 🔴 · ✅ e054-1: `interpretation` Feels conflicted about the financial reality of career mobility. — «That's true and I hate it.»

### e062 (test, fr, 449 chars, 19.8s)
- 🟢 · ✅ e062-1: `experience` Marche en forêt de Fontainebleau avec Thomas. — «Grande randonnée en forêt de Fontainebleau avec Thomas : 14 km autour des gorges d'Apremont.»
- 🔴 · ✅ e062-2: `preference` Préfère marcher plutôt que de courir. — «On a marché, pas couru (Thomas dit que la course c'est « mon truc à moi »).»
- ❌ dropped (this memory was not kept: its quote is not in the entry): `preference` Aime les odeurs de champignons et de feuilles mouillées. — «Une odeur de champignons et de feuilles mouillées.»
- ⚪ · ➕ unmatched: `preference` Préfère manger des sandwichs comté-cornichons, des pommes et boire du thé. — «sandwichs comté-cornichons, pommes, thermos de thé.»
- 🟢 · ✅ e062-3: `value` Vale la peine de ne pas parler de Lyon pour se détendre. — «On n'a pas parlé de Lyon une seule fois. C'était volontaire et c'était bien.»

### e069 (test, mixed, 384 chars, 19.4s)
- 🟢 · ✅ e069-1: `experience` Pratique le tandem linguistique avec Mateo. — «Premier tandem d'espagnol tonight with Mateo, un mec de Valence qui veut améliorer son français.»
- 🟢 · ✅ e069-2: `preference` Préfère le tandem linguistique aux applications d'apprentissage. — «This is SO much better than the app.»
- ⚪ · ➕ unmatched: `experience` Se rencontre avec Mateo dans un café à Oberkampf. — «On s'est retrouvés dans un café à Oberkampf»
- 🟢 · ➕ unmatched: `experience` Parle en espagnol et en français pendant les sessions de tandem. — «45 min en espagnol, 45 min en français.»
- 🟢 · ➕ unmatched: `experience` Corrige gentiment Mateo sur ses erreurs de français. — «He corrected me gently, I corrected his « je suis excité » (lol).»
- 🟢 · ✅ e069-1: `decision` Planifie de recommencer le tandem la semaine prochaine. — «On recommence la semaine prochaine.»

### e071 (test, en, 186 chars, 13.5s)
- 🟢 · ✅ e071-1 · 🌐 fr: `preference` Apprécie quand Thomas s'investit dans son travail. — «I love when he loves his job.»
- ⚪ · ➕ unmatched · 🌐 fr: `event` Écoute Thomas parler de sa classe terminale. — «talked about his terminale class for an hour.»
- 🔴 · ➕ unmatched · 🌐 fr: `event` Vive Thomas d'une émotion provoquée par un devoir d'élève. — «One of his students wrote an essay about the Commune that made him tear up.»
- 🔴 · ➕ unmatched · 🌐 fr: `event` Prépare Thomas un risotto aux champignons. — «Thomas made a mushroom risotto»

### e075 (test, fr, 553 chars, 20.9s)
- 🔴 · ✅ e075-4: `preference` Vise un salaire de 10 000 euros et un poste de lead. — «+10k de salaire ; un vrai poste de lead avec une équipe»
- 🟢 · ➕ unmatched: `value` Préfère une entreprise qui investit plutôt qu'une qui coupe. — «une boîte qui investit au lieu de couper»
- 🔴 · ➕ unmatched: `preference` Choisit la Croix-Rousse comme lieu de résidence. — «la Croix-Rousse.»
- 🟢 · ➕ unmatched: `value` Évalue positivement la proximité ferroviaire avec Marseille. — «Marseille et Hugo à 1h40 de train»
- 🔴 · ✅ e075-3: `preference` Prévoit de déménager à Lyon. — «Liste Lyon, version propre.»
- 🟢 · ✅ e075-1: `interpretation` Se sent tiraillé entre la fuite du travail et la recherche de sens. — «partir peut-être pour fuir le boulot plutôt que pour aller vers quelque chose.»
- 🕳️ missed e075-2: A 34 ans.

### e080 (test, fr, 137 chars, 9.4s)
- ⚪ · ➕ unmatched: `experience` S'ennuie avec une série nulle. — «On a mangé des œufs au plat devant une série nulle.»
- 🔴 · ➕ unmatched · ⚠️ misattributed? (Thomas came home exhausted from his school): `experience` Se sent épuisé après une réunion parents-profs. — «Thomas rentre épuisé du lycée de Montreuil, une réunion parents-profs qui a dégénéré.»

### e090 (test, en, 366 chars, 19.1s)
- 🟢 · ✅ e090-1: `preference` Does not want a partner to sacrifice anything. — «I said I didn't want him to sacrifice anything.»
- 🟢 · ➕ unmatched: `event` Had a heavy talk with Thomas about moving to Lyon. — «Heavy talk with Thomas tonight.»
- 🔴 · ➕ unmatched: `opinion` Believes that couples sometimes have to sacrifice things. — «He said 'that's what couples do sometimes'.»
- 🟢 · ✅ e090-3: `experience` Remembers the face Thomas made during the conversation. — «I keep thinking about the face he made.»
- ⚪ · ➕ unmatched: `decision` Did not decide anything before going to bed. — «We went to bed without deciding anything.»
- 🟢 · ✅ e090-2: `interpretation` Feels sadness about Thomas's potential unhappiness. — «But that he'd be sad, and he didn't want to hide it.»

### e096 (test, fr, 55 chars, 2.6s)

### e101 (test, fr, 399 chars, 17.0s)
- 🟢 · ✅ e101-1: `event` Félicite Thomas à son anniversaire en lui offrant des mugs qu'il a reconnus comme étant de son atelier. — «Je lui ai offert les deux mugs bleus de l'atelier.»
- ⚪ · ➕ unmatched: `event` Dîne avec Thomas au restaurant géorgien de la rue de la Fontaine-au-Roi. — «Dîner au restaurant géorgien de la rue de la Fontaine-au-Roi : khatchapouri, khinkalis, un vin orange très bizarre.»
- 🔴 · ➕ unmatched: `opinion` Évalue positivement l'année passée en citant Thomas. — «Il m'a dit « quelle que soit ta décision, cette année était belle ».»

### e104 (test, fr, 1605 chars, 31.1s)
- 🟢 · ✅ e104-1: `decision` Refuse l'offre d'Orsa pour garder un choix. — «Donc voilà ce que j'ai décidé : je refuse l'offre d'Orsa.»
- 🟢 · ✅ e104-5: `preference` Préfère échanger une augmentation pour plus de temps libre. — «Si l'entreprise ne peut pas payer plus, elle peut me donner du temps.»
- 🟢 · ➕ unmatched: `value` Vale la liberté de consacrer du temps à la poterie et à l'espagnol. — «avec mes vendredis libres, pour avoir du temps pour la poterie, l'espagnol et peut-être des projets perso.»
- 🟢 · ✅ e104-3: `experience` Sente une stagnation due aux coupes et au salaire gelé. — «Ce qui me pousse vers Lyon, honnêtement, c'est surtout ce qui ne va pas ici : les coupes, Boussole en pause, le salaire gelé, la sensation de stagner.»
- 🟢 · ✅ e104-1: `event` Envoye un email à Julien avant de changer d'avis. — «J'ai écrit le mail à Julien et je l'ai envoyé à 10h58, avant de pouvoir changer d'avis.»
- 🟢 · ✅ e104-3: `interpretation` Considère que partir serait fuir plutôt que de changer les choses. — «Si je pars, je pars pour fuir. Mamie avait raison, j'emporterais tout ça dans la valise.»
- 🕳️ missed e104-2: Va proposer à Sophie de passer à 80 % avec les vendredis libres.

### e113 (test, en, 1774 chars, 31.0s)
- 🟢 · ✅ e113-1: `preference` Drinks matcha latte from Kissa café after 3pm. — «Every day I bought a matcha latte after 3pm, I woke up between 3:50 and 4:30.»
- 🟢 · ✅ e113-2: `preference` Stops consuming caffeine after 2pm to improve sleep. — «So I stopped. No caffeine after 2pm, starting last Thursday.»
- ⚪ · ➕ unmatched: `experience` Felt grumpy and had a headache during the first two days of stopping caffeine. — «The first two days I had a headache and was grumpy in the onboarding workshop.»
- 🟢 · ✅ e113-3: `experience` Slept straight through until 6:10, 6:40, and 6:25 for three consecutive nights. — «But the last three nights I slept straight through until 6:10, 6:40 and 6:25. Three nights in a row.»
- 🟢 · ✅ e113-1: `interpretation` Believes the cause of insomnia was the matcha latte, not work stress or the Lyon trip. — «The cause of my insomnia wasn't Lyon, it wasn't the budget cuts, it wasn't my soul. It was a green drink with foam on top.»
- ⚪ · ➕ unmatched: `experience` Received a text message from Léa saying 'je t'envoie ma facture' after sharing the sleep graph. — «I texted Léa a screenshot of the graph and she replied 'je t'envoie ma facture'.»

### e114 (test, mixed, 145 chars, 14.4s)
- 🟢 · ✅ e114-1: `preference` Préfère éviter la caféine l'après-midi. — «plus de caféine l'après-midi.»
- ⚪ · ➕ unmatched: `experience` S'attend à ce que son déjeuner d'équipe soit annulé. — «Team lunch annulé, as usual.»
- 🔴 · ➕ unmatched: `experience` Réagit avec une expression de déception quand Bastien lui apporte un café. — «Il a fait une tête.»
- 🔴 · ➕ unmatched: `experience` Accepte le café apporté par Bastien sans le demander. — «Bastien m'a apporté un café sans que je demande.»

### e115 (test, fr, 97 chars, 7.6s)
- 🟢 · ✅ e115-1: `preference` Remplace le matcha de 16h par une tisane verveine. — «Remplacé le matcha de 16h par une tisane verveine.»
- ⚪ · ✅ e115-2: `experience` Dort. — «Je dors, moi.»
- ⚪ · ➕ unmatched: `experience` Subit le moquerie de ses collègues. — «Les collègues se moquent de moi.»

### e125 (test, mixed, 275 chars, 19.7s)
- 🟢 · ✅ e125-1: `experience` Dormait d'une traite pendant quatre jours après un voyage à Marseille. — «j'ai dormi d'une traite every single night.»
- 🔴 · ✅ e125-1: `preference` Préfère le matcha et se réveille à 4 heures du matin. — «No matcha, no 4am.»
- 🟢 · ✅ e125-2: `idea` Visualise un logo composé d'une roue et d'une vague. — «Hugo's logo already in my head : une roue, une vague.»
- 🔴 · ➕ unmatched: `event` Reçoit un mot de Mme Benali expliquant qu'elle a mangé une olive. — «Mme Benali a laissé un mot : « elle a mangé une olive, désolée ».»
- ⚪ · ➕ unmatched: `experience` Entend un animal nommé Pistache crier près de la porte. — «Pistache was waiting by the door, screaming.»

### e130 (test, en, 354 chars, 18.6s)
- 🟢 · ✅ e130-1: `preference` Prefers real conversation over language learning apps. — «real conversation beats the app by miles.»
- 🟢 · ✅ e130-1: `decision` Cancelled the Duolingo Super subscription. — «Came home and cancelled my Duolingo Super subscription.»
- ❌ dropped (this memory was not kept: its quote is not in the entry): `event` Spent thirty minutes talking about families with Mateo in Spanish. — «We talked for 30 minutes about our families, entirely in Spanish.»
- 🔴 · ✅ e130-1: `opinion` Feels sad about Mateo returning to Valencia. — «I'm a bit sad for the owl but real conversation beats the app by miles.»
- 🟢 · ✅ e130-2: `decision` Plans to find another tandem partner. — «Need to find another tandem partner.»
- 🔴 · ➕ unmatched: `event` Rode a tandem with Mateo. — «Fourth tandem with Mateo.»

### e132 (test, fr, 150 chars, 11.2s)
- 🟢 · ✅ e132-1: `preference` Dessine des roues et des vagues à côté de Thomas. — «J'ai dessiné des roues et des vagues à côté de lui.»
- ⚪ · ➕ unmatched: `experience` Permet à Pistache de s'asseoir sur ses travaux. — «Pistache s'est assise sur nos deux travaux.»
- 🔴 · ➕ unmatched: `value` Évalue l'équité de Chat. — «Chat très équitable.»

### e133 (test, en, 1669 chars, 31.7s)
- 🟢 · ➕ unmatched · 🌐 fr: `preference` Choisit de travailler à temps partiel pour avoir plus de temps libre. — «80%, four days a week, Fridays off, from January. Lower salary, of course, prorated.»
- 🟢 · ✅ e133-5 · 🌐 fr: `value` Préfère que l'entreprise lui donne du temps plutôt que des augmentations. — «I explained it's not about working less hard but about having room to breathe, and that if the company can't give raises right now, it can give time, which costs it less.»
- 🟢 · ✅ e133-1, e133-2 · 🌐 fr: `event` Obtient l'approbation de Sophie pour son arrangement de travail à temps partiel. — «She came back at 4pm. Approved. 80% from January 4th, Fridays off, salary prorated, and she wants me to keep leading the critique sessions.»
- 🟢 · ➕ unmatched · 🌐 fr: `decision` Décide de rester dans l'entreprise mais avec un nouveau mode de fonctionnement. — «I said no, I'd already declined, and that I wanted to stay, but differently.»
- 🟢 · ➕ unmatched · 🌐 fr: `experience` Se sent très nerveux avant de rencontrer Sophie pour présenter son projet. — «I was so nervous I'd rewritten the sentence nine times.»
- 🟢 · ➕ unmatched · 🌐 fr: `story` Apprend que Sophie a réussi à prolonger le contrat de Noé grâce à l'argumentation qu'elle a menée. — «when she escalated my request, she also used the moment to fight for Noé, arguing that the design team couldn't lose its junior while a senior was going part-time.»
- 🕳️ missed e133-3: Relieved that Noé's contract was extended until June.

### e137 (test, en, 301 chars, 20.3s)
- 🟢 · ✅ e137-3: `experience` Ran 10 km in the rain. — «Ran 10 km in the rain this morning along the canal.»
- 🟢 · ✅ e137-1: `experience` Felt a sharp pain on the outside of his left knee at km 7. — «Felt great until km 7, then a sharp pain on the outside of my left knee.»
- 🟢 · ✅ e137-2: `decision` Decided to stop running for at least a week. — «Decided: no running for at least a week.»
- 🟢 · ➕ unmatched: `preference` Plans to walk only instead of run. — «Walking only.»
- 🟢 · ➕ unmatched: `preference` Uses ice and stretching for knee pain. — «Ice and stretching.»
- ⚪ · ➕ unmatched: `experience` Received a text from Léa on a Sunday morning. — «Léa says (by text, on a Sunday morning, she's a saint).»

### e143 (test, en, 548 chars, 21.5s)
- 🟢 · ✅ e143-2: `opinion` Realizes rigid colleagues can be flexible when given a good reason. — «rigid on the surface isn't the same as closed.»
- 🟢 · ✅ e143-1: `experience` Had the best working session of the year with Bastien. — «it was the best working session I've had all year.»
- 🟢 · ➕ unmatched: `value` Appreciates colleagues who defend their work when others do not. — «He also defended my work in October when nobody else did.»
- 🟢 · ✅ e143-1: `decision` Corrects the mistaken belief that Bastien was closed to collaboration. — «I was wrong about Bastien.»
- 🟢 · ✅ e143-4: `preference` Values clear rules that allow fast movement without breaking things. — «His 'rules' are actually there so people like me can move fast without breaking things»
- 🔴 · ✅ e143-3: `experience` Notices that colleagues add personal touches like names to library tokens. — «he added my 6px radius to the library as a token, with my name in the description.»

### e145 (test, fr, 146 chars, 10.7s)
- 🔴 · ✅ e145-2: `preference` Préfère travailler tard le matin. — «Grasse mat jusqu'à 8h (!!).»
- 🟢 · ✅ e145-1: `preference` Aime travailler sur des logos. — «moi je finis le logo de Hugo.»
- 🔴 · ➕ unmatched · ⚠️ misattributed? (Thomas is the one grading papers): `preference` Aime que son animal dort sur ses copies. — «Pistache dort sur les copies, évidemment.»

### e148 (test, en, 318 chars, 21.0s)
- 🟢 · ✅ e148-1 · 🌐 fr: `decision` Planifie un voyage de deux semaines au Mexique en avril. — «Mexico is happening.»
- 🔴 · ✅ e148-2 · 🌐 fr: `preference` Préfère voyager avec un partenaire de tandem. — «Need to find a new tandem before Mateo leaves.»
- 🔴 · ✅ e148-1 · 🌐 fr: `value` Vale la peine de s'engager même si le coût est élevé. — «We booked the flights before we could chicken out, 740 € each with a stopover in Madrid.»
- 🟢 · ✅ e148-2 · 🌐 fr: `reasoning` Considère que son espagnol doit progresser rapidement. — «Now my Spanish has a deadline.»
- 🟢 · ✅ e148-3 · 🌐 fr: `decision` Avec Thomas, a décidé de visiter Mexico City puis Oaxaca. — «Mexico City first, then Oaxaca.»
- 🟢 · ✅ e148-1 · 🌐 fr: `event` A pris la décision de partir avec Thomas. — «Decision made with Thomas tonight: Mexico is happening.»
