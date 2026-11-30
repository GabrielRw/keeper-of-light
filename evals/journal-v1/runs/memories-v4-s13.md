# Memory extraction: qwen3.5-4b-q4_k_m/memories-v4

36 entries, 171 proposals about the user, 0 errors, 19.8s per entry (max 32.9s).

| Measure | Result |
| --- | --- |
| Core memories found (recall) | 44/51 (86%) |
| … dev | 5/5 (100%) |
| … test | 39/46 (85%) |
| … fr | 18/21 (86%) |
| … en | 20/24 (83%) |
| … mixed | 6/6 (100%) |
| … long | 7/12 (58%) |
| Core memories found by an accurate statement (hand-graded) | 39/51 (76%) |
| Kept proposals: accurate (hand-graded) | 79/160 (49%) |
| Kept proposals: true but trivial | 28/160 (18%) |
| Kept proposals: wrong | 53/160 (33%) |
| Optional memories found | 21/35 (60%) |
| Dropped: quote not in the entry | 11/171 (6%) |
| Kept proposals grounded in a gold passage | 85/160 (53%) |
| Kind agrees with gold (grounded only) | 52/85 (61%) |
| Misattributed (trap fired) | 10/160 (6%) |
| Wrong language | 1/160 (1%) |
| First person or "the user" | 0/160 (0%) |
| Kept on entries with nothing to remember | 8 |

## Details

Hand grades: 🟢 accurate · ⚪ trivial · 🔴 wrong

✅ grounded in gold · ➕ not in gold (read it: extra or wrong) · 🕳️ missed core memory

### e001 (dev, fr, 391 chars, 25.3s)
- 🟢 · ✅ e001-1: `preference` Tient un journal tous les jours cette année. — «J'ai envie de tenir ce journal tous les jours cette année, au moins quelques lignes.»
- 🟢 · ✅ e001-2, e001-3: `value` Veut mieux dormir. — «Objectifs flous : mieux dormir, reprendre la poterie, courir régulièrement, et arrêter de dire oui à tout au boulot.»
- 🟢 · ✅ e001-2, e001-3: `value` Veut reprendre la poterie. — «Objectifs flous : mieux dormir, reprendre la poterie, courir régulièrement, et arrêter de dire oui à tout au boulot.»
- 🟢 · ✅ e001-2, e001-3: `value` Veut courir régulièrement. — «Objectifs flous : mieux dormir, reprendre la poterie, courir régulièrement, et arrêter de dire oui à tout au boulot.»
- 🟢 · ✅ e001-2, e001-3: `value` Veut arrêter de dire oui à tout au boulot. — «Objectifs flous : mieux dormir, reprendre la poterie, courir régulièrement, et arrêter de dire oui à tout au boulot.»
- ⚪ · ✅ e001-4: `experience` A une pistache qui boude et refuse de la regarder. — «Pistache boude depuis qu'on est revenus de Bretagne, elle dort sur le pull de Thomas et refuse de me regarder.»

### e002 (dev, en, 127 chars, 8.3s)
- 🔴 · ➕ unmatched · ⚠️ misattributed? (Thomas grades essays): `experience` Grades essays on the kitchen table. — «Thomas is already grading his first batch of essays on the kitchen table, red pen and all.»
- 🔴 · ➕ unmatched: `preference` Values the end of the holidays. — «Can't believe the holidays are over.»

### e003 (dev, fr, 113 chars, 9.1s)
- 🔴 · ➕ unmatched: `preference` Aime le café et le pain grillé. — «Café, tartines, pluie.»
- ⚪ · ➕ unmatched: `experience` Regarde le chat Pistache avec attention. — «Pistache a encore fait tomber le basilic de l'étagère en me regardant droit dans les yeux.»

### e005 (dev, fr, 75 chars, 8.6s)
- 🟢 · ✅ e005-1: `experience` Se réveille à 4h10. — «Réveillée à 4h10.»
- 🔴 · ➕ unmatched: `preference` Note l'intérêt du plafond à l'aube. — «Le plafond est très intéressant à cette heure-là.»

### e010 (dev, fr, 213 chars, 17.4s)
- 🔴 · ✅ e010-1: `experience` Raconte des messages de recruteurs à des collègues lors des dîners. — «J'ai raconté le message de la recruteuse à Thomas pendant le dîner»
- 🔴 · ➕ unmatched: `opinion` S'attend à ce que les recruteurs proposent des emplois à Lyon. — «« Lyon ? Et tu ferais quoi, tu mangerais des quenelles tous les soirs ? »»
- 🔴 · ➕ unmatched: `experience` Change de sujet rapidement après les discussions sur l'emploi. — «On est passés à autre chose.»
- 🔴 · ➕ unmatched: `preference` Préfère les discussions sur la cuisine et le repos aux détails des offres d'emploi. — «Pâtes au pesto, série, dodo.»

### e012 (test, mixed, 251 chars, 25.5s)
- 🔴 · ➕ unmatched · ⚠️ misattributed? (Bastien is the design-system lead and gave the spacing lecture): `experience` Se plaint que le nouveau lead design system impose des espacements multiples de quatre. — «Bastien, le nouveau lead design system, m'a expliqué pendant vingt minutes why every spacing must be a multiple of 4.»
- 🟢 · ✅ e012-2: `preference` Considère qu'il est inutile de lui expliquer pourquoi les espacements doivent être multiples de quatre. — «Genre, je sais, Bastien.»
- 🟢 · ✅ e012-1: `fact` Est designer depuis huit ans. — «Je suis designer depuis huit ans.»
- 🔴 · ➕ unmatched: `experience` Boit une bière tiède pendant les rencontres au bureau. — «Bref, j'ai bu une bière tiède et je suis rentrée.»
- 🔴 · ➕ unmatched: `experience` Se sent frustrée par les règles de design imposées par le nouveau lead. — «Friday drinks au bureau. Bastien, le nouveau lead design system, m'a expliqué pendant vingt minutes why every spacing must be a multiple of 4.»
- 🔴 · ➕ unmatched: `experience` Rentre chez elle après les rencontres professionnelles. — «Bref, j'ai bu une bière tiède et je suis rentrée.»

### e016 (test, fr, 278 chars, 21.2s)
- 🟢 · ✅ e016-1: `experience` Courut 8 km en 46 minutes ce matin. — «Course ce matin aux Buttes-Chaumont : 8 km en 46 minutes»
- 🟢 · ✅ e016-2: `preference` Voulut s'inscrire à une course de 10 km en octobre. — «Je veux m'inscrire à une course de 10 km en octobre»
- ⚪ · ➕ unmatched: `experience` S'est entraîné en courant trois fois autour du parc. — «trois tours du parc plus l'aller-retour»
- ⚪ · ➕ unmatched · ⚠️ misattributed? (other people did tai-chi): `experience` A couru en présence de personnes pratiquant le tai-chi. — «Il y avait plein de gens qui faisaient du tai-chi près du temple de la Sibylle»
- ⚪ · ➕ unmatched: `experience` A réussi à tenir ses genoux pendant la course. — «Les genoux ont tenu»

### e017 (test, en, 277 chars, 20.5s)
- 🔴 · ➕ unmatched · ⚠️ misattributed? (Hugo works at the port and wants to open a bike shop): `decision` Plans to open a bike repair shop. — «says he's thinking of quitting to open a bike repair shop.»
- 🔴 · ➕ unmatched: `preference` Has fixed bikes for friends in his garage forever. — «He's been fixing bikes for friends in his garage forever»
- 🟢 · ➕ unmatched: `opinion` Thinks his brother's plan is not crazy. — «so it's not crazy.»
- 🟢 · ✅ e017-2: `value` Anticipates his mother will be upset by the change. — «Mum will freak out though.»
- 🟢 · ✅ e017-1: `experience` Spoke with his brother Hugo on the phone. — «Called my brother Hugo tonight.»
- 🟢 · ➕ unmatched: `interpretation` Perceives his brother as restless. — «He sounds restless.»

### e018 (test, en, 259 chars, 21.5s)
- 🟢 · ✅ e018-4: `preference` Learns Spanish on Duolingo for ten minutes daily. — «Ten minutes a day.»
- ❌ dropped (this memory was not kept: its quote is not in the entry): `preference` Plans to visit Mexico next spring. — «Thomas and I keep talking about going to Mexico next spring.»
- 🟢 · ✅ e018-3: `preference` Believes the Duolingo app might be all they need. — «Honestly I think this app might be all I need.»
- ⚪ · ➕ unmatched: `preference` Is motivated by a little owl. — «The little owl is weirdly motivating.»
- ❌ dropped (this memory was not kept: its quote is not in the entry): `preference` Talks with Thomas about future travel plans. — «Thomas and I keep talking about going to Mexico next spring.»
- 🟢 · ➕ unmatched: `preference` Wants to learn more than just pointing at menus. — «so I want to be able to do more than point at menus.»
- 🕳️ missed e018-1: Started learning Spanish on Duolingo.
- 🕳️ missed e018-2: Talks with Thomas about going to Mexico next spring.

### e021 (test, fr, 1718 chars, 31.7s)
- 🔴 · ✅ e021-5 · ⚠️ misattributed? (the CEO kept saying sobriété): `opinion` Est énervée par les discours de sobriété d'un nouveau manager. — «Bastien a dit très fort que c'était « une opportunité pour se concentrer sur l'essentiel », ce qui m'a un peu énervée.»
- 🟢 · ➕ unmatched: `experience` Se concentre difficilement sur son travail en raison de l'ambiance tendue. — «Impossible de me concentrer.»
- 🟢 · ✅ e021-4: `opinion` Doute de la survie du projet Boussole car il ne rapporte rien. — «Je me demande si le projet va survivre à tout ça, vu qu'il ne rapporte rien pour l'instant.»
- 🔴 · ➕ unmatched: `experience` Doit supporter le fait que son collègue Noé ne sera pas renouvelé en CDI. — «Je vais devoir le regarder dans les yeux tous les jours en sachant ça.»
- 🔴 · ✅ e021-3: `preference` Préfère garder les mauvaises nouvelles pour elle-même. — «Mais elle m'a dit, en me demandant de garder ça pour moi, que le contrat de Noé, notre designer junior en CDD, ne sera pas renouvelé en décembre.»
- ⚪ · ➕ unmatched: `experience` Compte les répétitions du mot « sobriété » prononcé par le CEO. — «Il a utilisé le mot « sobriété » au moins six fois. J'ai compté.»
- 🕳️ missed e021-1: Son entreprise coupe 20 % du budget produit et marketing et gèle les embauches.
- 🕳️ missed e021-2: Son poste n'est pas menacé, d'après Sophie.

### e023 (test, en, 274 chars, 13.4s)
- 🔴 · ✅ e023-2: `experience` Rejected a new button variant by a colleague. — «Bastien rejected my new button variant for the Boussole onboarding because it 'doesn't exist in the library'.»
- 🟢 · ✅ e023-1: `opinion` Finds a colleague too rigid. — «He's so rigid. Rules for the sake of rules.»
- 🔴 · ✅ e023-1: `decision` Decides not to enjoy working with a colleague. — «I don't think I'm going to enjoy working with him.»

### e026 (test, mixed, 129 chars, 14.2s)
- ⚪ · ➕ unmatched: `preference` Mange sa salade en silence. — «J'ai mangé ma salade en silence.»
- ⚪ · ✅ e026-1: `experience` Entend des rumeurs sur des réductions au travail. — «everyone's talking about the cuts.»
- ⚪ · ➕ unmatched: `experience` Écoute des rumeurs sans en savoir rien. — «Rumeurs partout, nobody knows anything.»
- 🔴 · ➕ unmatched: `experience` Dîne avec l'équipe. — «Lunch avec l'équipe»

### e040 (test, en, 137 chars, 12.0s)
- 🟢 · ✅ e040-1: `preference` Drinks matcha latte at Kissa. — «Afternoon matcha latte at Kissa, the tiny café downstairs from the office.»
- 🟢 · ✅ e040-1: `preference` Likes the ten minutes spent at the café. — «My favourite ten minutes of the day.»
- 🟢 · ➕ unmatched: `preference` Prefers matcha latte over coffee. — «At least it's not coffee.»

### e041 (test, fr, 304 chars, 21.9s)
- 🟢 · ✅ e041-1: `experience` Se réveille entre 4h et 4h30 chaque nuit. — «Je me réveille toujours entre 4h et 4h30, et impossible de me rendormir.»
- 🟢 · ✅ e041-3: `preference` Place le téléphone dans la cuisine pour améliorer son sommeil. — «On a mis le téléphone dans la cuisine ce soir.»
- 🟢 · ✅ e041-2: `opinion` Attribue ses insomnies au stress du travail. — «Je pense que c'est le stress du boulot.»
- 🟢 · ➕ unmatched: `experience` Lit des articles sur l'hygiène du sommeil. — «J'ai lu des trucs sur l'hygiène du sommeil : pas d'écran une heure avant, chambre à 18°, pas d'alcool.»
- 🟢 · ✅ e041-4: `experience` Sens que ses nuits s'aggravent progressivement. — «Les nuits sont de pire en pire.»

### e044 (test, en, 267 chars, 19.6s)
- 🔴 · ✅ e044-1: `preference` Values consistency over actual language acquisition. — «It rewards me for showing up, not for learning.»
- 🟢 · ➕ unmatched: `experience` Tried to speak Spanish but produced only one sentence. — «I tried to tell Thomas what I did today in Spanish and only managed 'yo como una manzana'.»
- 🟢 · ✅ e044-1: `opinion` Believes the app functions more as a game than a teacher. — «I'm starting to think this app is a game, not a teacher.»
- 🟢 · ✅ e044-2: `experience` Maintains a twelve-day streak on Duolingo. — «Duolingo streak: 12 days.»
- ⚪ · ➕ unmatched: `experience` Communicated with a person named Thomas. — «I tried to tell Thomas what I did today in Spanish»

### e054 (test, en, 404 chars, 23.3s)
- 🔴 · ✅ e054-1: `preference` Hates the idea that moving jobs costs more than staying put. — «I hate it.»
- 🟢 · ✅ e054-1: `experience` Had a long talk with Thomas about Lyon. — «Long talk with Thomas about Lyon tonight, the real one.»
- ⚪ · ➕ unmatched · ⚠️ misattributed? (Thomas is the teacher who would need a transfer): `opinion` Thinks moving is more than just quitting for a teacher. — «He explained that for a teacher, moving isn't just quitting»
- ⚪ · ➕ unmatched · ⚠️ misattributed? (Thomas is the teacher who would need a transfer): `reasoning` Understands that a teacher needs a mutation to move academies. — «he'd have to ask for a 'mutation' to the Lyon académie»
- ⚪ · ➕ unmatched: `experience` Listened to Thomas explain the costs of moving. — «He said 'I'm not saying no, I'm saying it costs me more than it costs you.'»
- ⚪ · ➕ unmatched: `opinion` Believes Thomas is calmer than last week. — «He was calmer than last week.»

### e062 (test, fr, 449 chars, 25.4s)
- 🟢 · ✅ e062-1: `event` Fait une randonnée en forêt de Fontainebleau avec Thomas. — «Grande randonnée en forêt de Fontainebleau avec Thomas»
- 🔴 · ➕ unmatched: `preference` Préfère marcher plutôt que de courir. — «On a marché, pas couru»
- 🟢 · ✅ e062-3: `value` Apprécie le silence et l'absence de discussion sur Lyon. — «On n'a pas parlé de Lyon une seule fois. C'était volontaire et c'était bien.»
- ⚪ · ➕ unmatched: `experience` Profite des odeurs de champignons et de feuilles mouillées dans la forêt. — «une odeur de champignons et de feuilles mouillées.»
- ⚪ · ➕ unmatched: `preference` Choisit des sandwiches comté-cornichons et des pommes pour le pique-nique. — «sandwichs comté-cornichons, pommes, thermos de thé.»
- 🔴 · ✅ e062-3: `interpretation` Évite les sujets personnels comme Lyon pour se concentrer sur la nature. — «On n'a pas parlé de Lyon une seule fois.»

### e069 (test, mixed, 384 chars, 25.7s)
- 🔴 · ✅ e069-1: `experience` Participe à des tandems d'échange linguistique avec des natifs. — «Premier tandem d'espagnol tonight with Mateo, un mec de Valence qui veut améliorer son français.»
- 🟢 · ✅ e069-2: `preference` Préfère les échanges linguistiques en personne aux applications d'apprentissage. — «This is SO much better than the app.»
- 🟢 · ✅ e069-2: `experience` Réussit à parler plus d'espagnol en une heure qu'en trois semaines avec Duolingo. — «J'ai plus parlé en une heure qu'en trois semaines de Duolingo.»
- 🟢 · ✅ e069-1: `decision` Planifie de recommencer le tandem la semaine prochaine. — «On recommence la semaine prochaine.»
- 🔴 · ➕ unmatched: `experience` Se rend dans un café à Oberkampf pour rencontrer ses partenaires d'échange. — «On s'est retrouvés dans un café à Oberkampf»
- 🟢 · ➕ unmatched: `experience` Corrige gentiment les erreurs de son partenaire lors des échanges. — «He corrected me gently, I corrected his « je suis excité » (lol).»

### e071 (test, en, 186 chars, 18.3s)
- 🔴 · ✅ e071-1: `preference` Appreciates when teachers love their job. — «I love when he loves his job.»
- ⚪ · ➕ unmatched: `experience` Observed Thomas making mushroom risotto. — «Thomas made a mushroom risotto»
- ⚪ · ➕ unmatched: `experience` Listened to Thomas discuss his terminale class for an hour. — «talked about his terminale class for an hour»
- 🔴 · ➕ unmatched: `event` Watched Thomas tear up after reading a student essay about the Commune. — «made him tear up»
- 🔴 · ➕ unmatched: `interpretation` Likely feels deeply connected to his students' work. — «One of his students wrote an essay about the Commune that made him tear up»

### e075 (test, fr, 553 chars, 26.2s)
- 🟢 · ✅ e075-4: `preference` Préfère un poste de lead avec une équipe dans une boîte qui investit. — «un vrai poste de lead avec une équipe»
- 🔴 · ✅ e075-4: `preference` Vise un salaire de plus de 10 000 euros. — «+10k de salaire»
- 🟢 · ✅ e075-2: `value` Valorise la stabilité sociale et craint de recommencer de zéro à 34 ans. — «recommencer de zéro socialement à 34 ans»
- 🔴 · ➕ unmatched: `value` Privilégie les lieux de vie comme la Croix-Rousse et Marseille. — «Marseille et Hugo à 1h40 de train ; la Croix-Rousse.»
- 🟢 · ✅ e075-5: `value` Attache de l'importance à l'atelier de poterie et à Mireille. — «l'atelier de poterie et Mireille»
- 🟢 · ✅ e075-1: `interpretation` Éprouve une hésitation entre fuir le travail et construire quelque chose de nouveau. — «partir peut-être pour fuir le boulot plutôt que pour aller vers quelque chose.»

### e080 (test, fr, 137 chars, 13.4s)
- ❌ dropped (this memory was not kept: its quote is not in the entry): `experience` Rentre épuisé du lycée de Montreuil. — «Thomas rentre épuisé du lycée de Montreuil.»
- 🔴 · ➕ unmatched · ⚠️ misattributed? (Thomas came home exhausted from his school): `experience` Participe à une réunion parents-profs qui a dégénéré. — «une réunion parents-profs qui a dégénéré.»
- 🔴 · ➕ unmatched: `preference` Mange des œufs au plat après une réunion difficile. — «On a mangé des œufs au plat devant une série nulle.»

### e090 (test, en, 366 chars, 20.8s)
- 🟢 · ✅ e090-1: `decision` Decided not to want Thomas to sacrifice anything. — «I said I didn't want him to sacrifice anything.»
- ❌ dropped (this memory was not kept: its quote is not in the entry): `preference` Values honesty over hiding feelings. — «He said he'd be sad, and he didn't want to hide it.»
- 🟢 · ➕ unmatched: `experience` Had a heavy talk with Thomas about moving to Lyon. — «Heavy talk with Thomas tonight.»
- 🟢 · ✅ e090-3: `interpretation` Reflects on the emotional impact of Thomas's reaction. — «I keep thinking about the face he made.»
- 🔴 · ➕ unmatched: `opinion` Believes that couples sometimes make sacrifices. — «He said 'that's what couples do sometimes'.»
- ⚪ · ➕ unmatched: `event` Went to bed without deciding anything. — «We went to bed without deciding anything.»

### e096 (test, fr, 55 chars, 8.8s)
- 🔴 · ➕ unmatched: `preference` Sensible à la pluie. — «Pluie, pluie, pluie.»
- ⚪ · ➕ unmatched: `experience` Trouve le sol du métro glissant. — «Le sol du métro est une patinoire.»

### e101 (test, fr, 399 chars, 17.3s)
- 🟢 · ✅ e101-1: `event` Félicite Thomas à son anniversaire en lui offrant deux mugs bleus faits par l'atelier. — «Je lui ai offert les deux mugs bleus de l'atelier.»
- ⚪ · ➕ unmatched: `event` Dîne avec Thomas au restaurant géorgien de la rue de la Fontaine-au-Roi. — «Dîner au restaurant géorgien de la rue de la Fontaine-au-Roi : khatchapouri, khinkalis, un vin orange très bizarre.»
- 🔴 · ➕ unmatched: `opinion` Évalue positivement l'année passée en citant les paroles de Thomas. — «Il m'a dit « quelle que soit ta décision, cette année était belle ».»

### e104 (test, fr, 1605 chars, 32.2s)
- 🟢 · ✅ e104-1: `decision` Refuse l'offre d'Orsa pour ne pas accepter de résignation. — «Donc voilà ce que j'ai décidé : je refuse l'offre d'Orsa.»
- 🟢 · ✅ e104-5: `preference` Préfère échanger une augmentation en argent pour plus de temps libre. — «Si l'entreprise ne peut pas payer plus, elle peut me donner du temps.»
- 🔴 · ✅ e104-4: `value` Vale la peine de travailler pour garder le contrôle de son emploi du temps. — «Si je reste, je veux que ce soit un choix et pas une résignation.»
- 🟢 · ✅ e104-3: `experience` Se sent poussée vers Lyon par les conditions actuelles de son travail. — «Ce qui me pousse vers Lyon, honnêtement, c'est surtout ce qui ne va pas ici : les coupes, Boussole en pause, le salaire gelé, la sensation de stagner.»
- 🔴 · ✅ e104-1: `event` Envoie un email à Julien pour proposer un accord sur la charge de travail. — «J'ai écrit le mail à Julien et je l'ai envoyé à 10h58, avant de pouvoir changer d'avis.»
- 🔴 · ✅ e104-3: `reasoning` Considère que fuir son environnement est préférable à s'y résigner. — «Si je pars, je pars pour fuir. Mamie avait raison, j'emporterais tout ça dans la valise.»
- 🕳️ missed e104-2: Va proposer à Sophie de passer à 80 % avec les vendredis libres.

### e113 (test, en, 1774 chars, 32.9s)
- 🟢 · ➕ unmatched: `preference` Drinks matcha latte from Kissa café. — «every matcha latte from Kissa, the café downstairs from the office, shows up as a 5.20 € card payment»
- 🟢 · ✅ e113-1: `experience` Wakes up between 3:50 and 4:30 after drinking matcha after 3pm. — «Every day I bought a matcha latte after 3pm, I woke up between 3:50 and 4:30.»
- 🟢 · ✅ e113-2: `decision` Stopped drinking caffeine after 2pm. — «So I stopped. No caffeine after 2pm, starting last Thursday.»
- 🟢 · ✅ e113-3: `experience` Slept straight through until 6:10, 6:40, and 6:25 for three consecutive nights. — «But the last three nights I slept straight through until 6:10, 6:40 and 6:25. Three nights in a row.»
- 🟢 · ✅ e113-1: `opinion` Believes the cause of insomnia was a green drink with foam on top. — «The cause of my insomnia wasn't Lyon, it wasn't the budget cuts, it wasn't my soul. It was a green drink with foam on top.»
- ⚪ · ➕ unmatched: `experience` Has a headache and feels grumpy in the onboarding workshop after stopping caffeine. — «The first two days I had a headache and was grumpy in the onboarding workshop.»

### e114 (test, mixed, 145 chars, 15.7s)
- 🟢 · ✅ e114-1: `preference` Préfère éviter la caféine l'après-midi. — «plus de caféine l'après-midi.»
- ⚪ · ➕ unmatched: `experience` S'attend à ce que son déjeuner d'équipe soit annulé. — «Team lunch annulé, as usual.»
- 🔴 · ➕ unmatched: `experience` Accepte un café offert par Bastien sans demander. — «Bastien m'a apporté un café sans que je demande.»
- ⚪ · ➕ unmatched: `opinion` Répond négativement quand on lui propose du café. — «I said no thanks»

### e115 (test, fr, 97 chars, 10.7s)
- 🟢 · ✅ e115-1: `preference` Remplace le matcha de 16h par une tisane verveine. — «Remplacé le matcha de 16h par une tisane verveine.»
- 🟢 · ✅ e115-2: `experience` Dort alors que les collègues se moquent de lui. — «Les collègues se moquent de moi. Je dors, moi.»

### e125 (test, mixed, 275 chars, 23.6s)
- 🟢 · ✅ e125-1: `experience` A dormi d'une traite pendant quatre jours. — «j'ai dormi d'une traite every single night.»
- 🔴 · ✅ e125-1: `preference` Préfère le matcha. — «No matcha, no 4am.»
- 🔴 · ✅ e125-2: `experience` A vu un logo de Hugo composé d'une roue et d'une vague. — «Hugo's logo already in my head : une roue, une vague.»
- 🔴 · ➕ unmatched: `experience` A reçu un mot de Mme Benali expliquant qu'elle a mangé une olive. — «Mme Benali a laissé un mot : « elle a mangé une olive, désolée ».»
- ⚪ · ➕ unmatched: `experience` A entendu Pistache crier en attendant par la porte. — «Pistache was waiting by the door, screaming.»
- ⚪ · ➕ unmatched: `experience` A voyagé en train depuis Marseille. — «Train back from Marseille.»

### e130 (test, en, 354 chars, 21.0s)
- 🟢 · ✅ e130-1: `decision` Cancelled a Duolingo Super subscription. — «Came home and cancelled my Duolingo Super subscription.»
- 🟢 · ✅ e130-1: `preference` Values real conversation over language learning apps. — «real conversation beats the app by miles.»
- ❌ dropped (this memory was not kept: its quote is not in the entry): `event` Spent thirty minutes talking about families in Spanish with Mateo. — «We talked for 30 minutes about our families, entirely in Spanish.»
- 🔴 · ✅ e130-1: `fact` Is sad about Mateo returning to Valencia. — «I'm a bit sad for the owl but real conversation beats the app by miles.»
- 🟢 · ✅ e130-2: `decision` Plans to find another tandem partner. — «Need to find another tandem partner.»
- 🟢 · ➕ unmatched: `fact` Has a tandem partner named Mateo. — «Fourth tandem with Mateo.»

### e132 (test, fr, 150 chars, 18.9s)
- 🟢 · ✅ e132-1: `preference` Dessine des roues et des vagues. — «J'ai dessiné des roues et des vagues à côté de lui.»
- 🔴 · ➕ unmatched: `experience` S'assoit sur les travaux de Thomas et de l'utilisateur. — «Pistache s'est assise sur nos deux travaux.»
- 🔴 · ➕ unmatched: `interpretation` Valeure de l'équité dans le partage de l'espace. — «Chat très équitable.»
- 🔴 · ➕ unmatched · ⚠️ misattributed? (Thomas is the one grading papers): `experience` Corrige des copies. — «Thomas corrige encore des copies.»
- 🔴 · ✅ e132-1: `experience` Travaille avec Thomas. — «Thomas corrige encore des copies. J'ai dessiné des roues et des vagues à côté de lui.»

### e133 (test, en, 1669 chars, 24.5s)
- 🟢 · ➕ unmatched: `event` Negotiated a part-time work arrangement with Sophie. — «80%, four days a week, Fridays off, from January.»
- ❌ dropped (this memory was not kept: its quote is not in the entry): `value` Prioritizes having room to breathe over working harder. — «I explained it's not about working less hard but about having room to breathe.»
- 🔴 · ➕ unmatched: `event` Helped secure a contract extension for a junior designer named Noé. — «They found budget to extend his contract until June.»
- 🟢 · ✅ e133-3: `experience` Felt emotional relief after learning Noé would stay. — «I almost cried in the corridor.»
- ❌ dropped (this memory was not kept: its quote is not in the entry): `preference` Prepares detailed documentation for professional meetings. — «I had prepared it like a client pitch: a one-page doc, my impact over the year.»
- 🟢 · ➕ unmatched: `experience` Felt nervous enough to rewrite a single sentence nine times. — «I was so nervous I'd rewritten the sentence nine times.»
- 🕳️ missed e133-1: Got a 80% schedule approved from January 4th, with Fridays off.
- 🕳️ missed e133-2: Keeps leading the design critique sessions.

### e137 (test, en, 301 chars, 23.4s)
- 🟢 · ✅ e137-3: `experience` Ran 10 km in the rain. — «Ran 10 km in the rain this morning along the canal.»
- 🟢 · ✅ e137-1: `experience` Felt a sharp pain on the outside of his left knee at km 7. — «Felt great until km 7, then a sharp pain on the outside of my left knee.»
- 🟢 · ✅ e137-2: `decision` Decided to stop running for at least a week. — «Decided: no running for at least a week.»
- 🟢 · ➕ unmatched: `preference` Prefers walking over running during recovery. — «Walking only.»
- 🟢 · ➕ unmatched: `opinion` Thinks Léa is a saint for texting advice on a Sunday morning. — «Léa says (by text, on a Sunday morning, she's a saint).»
- 🟢 · ✅ e137-1: `interpretation` Likely suspects the IT band is the source of the knee pain. — «Probably the IT band, Léa says»

### e143 (test, en, 548 chars, 23.7s)
- 🟢 · ✅ e143-2: `opinion` Realizes rigid colleagues can be valuable partners. — «rigid on the surface isn't the same as closed.»
- 🟢 · ✅ e143-1: `experience` Had the best working session of the year with a colleague. — «it was the best working session I've had all year.»
- 🟢 · ➕ unmatched · 🌐 fr: `value` Appreciates colleagues who defend one's work. — «He also defended my work in October when nobody else did.»
- ❌ dropped (this memory was not kept: its quote is not in the entry): `reasoning` Understands that surface rigidity does not equal closedness. — «His 'rules' are actually there so people like me can move fast without breaking things, and he bends them when there's a good reason.»
- 🟢 · ✅ e143-1: `decision` Corrects a previous negative assessment of a coworker. — «I was wrong about Bastien.»
- ❌ dropped (this memory was not kept: its quote is not in the entry): `preference` Values clear rules that allow for fast movement. — «His 'rules' are actually there so people like me can move fast without breaking things.»

### e145 (test, fr, 146 chars, 15.8s)
- 🔴 · ✅ e145-1 · ⚠️ misattributed? (Thomas is the one grading papers): `preference` Préfère finir le logo de Hugo plutôt que de corriger des copies. — «Thomas corrige ses copies, moi je finis le logo de Hugo.»
- 🔴 · ➕ unmatched: `experience` Dort sur les copies de Thomas. — «Pistache dort sur les copies, évidemment.»
- 🔴 · ✅ e145-2: `experience` Se réveille très tôt le matin. — «Grasse mat jusqu'à 8h (!!).»
- 🔴 · ➕ unmatched: `experience` Travaille le 11 novembre. — «11 novembre, férié.»

### e148 (test, en, 318 chars, 22.0s)
- 🟢 · ✅ e148-1: `decision` Plans a two-week trip to Mexico City and Oaxaca in April. — «Mexico is happening.»
- ⚪ · ✅ e148-2: `preference` Values the opportunity to practice Spanish. — «Now my Spanish has a deadline.»
- ❌ dropped (this memory was not kept: its quote is not in the entry): `decision` Booked flights for the trip before changing plans. — «We booked the flights before we could chicken out.»
- 🟢 · ✅ e148-2: `preference` Needs to find a new tandem before Mateo leaves. — «Need to find a new tandem before Mateo leaves.»
- ❌ dropped (this memory was not kept: its quote is not in the entry): `reasoning` Decided to go during Thomas's spring holidays. — «Two weeks in April, during his spring holidays, April 11 to 26.»
- 🟢 · ➕ unmatched: `fact` Pays 740 euros each for the flights with a stopover in Madrid. — «740 € each with a stopover in Madrid.»
