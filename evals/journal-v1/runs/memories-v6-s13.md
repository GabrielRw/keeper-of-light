# Memory extraction: qwen3.5-4b-q4_k_m/memories-v6

36 entries, 111 proposals about the user, 0 errors, 24.3s per entry (max 65.7s).

| Measure | Result |
| --- | --- |
| Core memories found (recall) | 43/51 (84%) |
| … dev | 5/5 (100%) |
| … test | 38/46 (83%) |
| … fr | 19/21 (90%) |
| … en | 20/24 (83%) |
| … mixed | 4/6 (67%) |
| … long | 8/12 (67%) |
| Core memories found by an accurate statement (hand-graded) | 40/51 (78%) |
| Kept proposals: accurate (hand-graded) | 76/106 (72%) |
| Kept proposals: true but trivial | 18/106 (17%) |
| Kept proposals: wrong | 12/106 (11%) |
| Optional memories found | 21/35 (60%) |
| Dropped: quote not in the entry | 5/111 (5%) |
| Kept proposals grounded in a gold passage | 76/106 (72%) |
| Kind agrees with gold (grounded only) | 58/76 (76%) |
| Misattributed (trap fired) | 1/106 (1%) |
| Wrong language | 0/106 (0%) |
| First person or "the user" | 0/106 (0%) |
| Kept on entries with nothing to remember | 2 |

## The check (flags, does not drop)

| Measure | Result |
| --- | --- |
| Doubted | 16/106 (15%) |
| … wrong proposals doubted (caught) | 6/12 (50%) |
| … trivial proposals doubted | 2/18 (11%) |
| … accurate proposals doubted | 8/76 (11%) |
| Wrong among doubted | 6/16 (38%) |
| Wrong among not doubted | 6/90 (7%) |

## Labels (prompt v6)

Marked as about someone else (no statement): 23. Status: did 46, feels_or_thinks 40, habit 11, wants_or_plans 14.

## Details

Hand grades: 🟢 accurate · ⚪ trivial · 🔴 wrong

✅ grounded in gold · ➕ not in gold (read it: extra or wrong) · 🕳️ missed core memory

### e001 (dev, fr, 391 chars, 19.2s)
- 👥 about someone else (no statement): «Pistache boude depuis qu'on est revenus de Bretagne, elle dort sur le pull de Thomas et refuse de me regarder.»
- 🟢 · ✅ e001-1: `idea` Veut tenir le journal tous les jours cette année. — «J'ai envie de tenir ce journal tous les jours cette année, au moins quelques lignes.»
- 🟢 · ✅ e001-2, e001-3: `idea` Planifie de mieux dormir, de reprendre la poterie, de courir régulièrement et d'arrêter de dire oui à tout au travail. — «Objectifs flous : mieux dormir, reprendre la poterie, courir régulièrement, et arrêter de dire oui à tout au boulot.»

### e002 (dev, en, 127 chars, 9.8s)
- ⚪ · ➕ unmatched: `opinion` Feels the holidays are already over. — «Can't believe the holidays are over.»
- 👥 about someone else (no statement): «Thomas is already grading his first batch of essays on the kitchen table, red pen and all.»

### e003 (dev, fr, 113 chars, 9.6s)
- 🔴 · ➕ unmatched · ⚠️ misattributed? (the cat knocked the basil over) · ❓ doubted: `fact` A encore fait tomber le basilic de l'étagère en la regardant droit dans les yeux. — «Pistache a encore fait tomber le basilic de l'étagère en me regardant droit dans les yeux.»

### e005 (dev, fr, 75 chars, 17.2s)
- 🟢 · ✅ e005-1: `experience` Se réveille à 4h10. — «Réveillée à 4h10.»
- ❌ dropped (this memory was not kept: its quote is not in the entry): `experience` Se réveille à 4h10 régulièrement. — «Encore.»
- 🔴 · ➕ unmatched: `opinion` Trouve le plafond intéressant à 4h10. — «Le plafond est très intéressant à cette heure-là.»

### e010 (dev, fr, 213 chars, 17.9s)
- 👥 about someone else (no statement): «Lyon ? Et tu ferais quoi, tu mangerais des quenelles tous les soirs ?»
- 🟢 · ✅ e010-1: `event` A raconté le message de la recruteuse à Thomas pendant le dîner. — «J'ai raconté le message de la recruteuse à Thomas pendant le dîner»
- ⚪ · ➕ unmatched: `event` A changé de sujet vers des pâtes au pesto, une série et le sommeil. — «On est passés à autre chose. Pâtes au pesto, série, dodo.»

### e012 (test, mixed, 251 chars, 25.4s)
- 🔴 · ➕ unmatched · ❓ doubted: `opinion` Trouve l'explication de Bastien sur les multiples de 4 pour les espacements absurde. — «Bastien, le nouveau lead design system, m'a expliqué pendant vingt minutes why every spacing must be a multiple of 4.»
- 🔴 · ✅ e012-2 · ❓ doubted: `opinion` Estime que son opinion sur les multiples de 4 est inutile. — «Genre, je sais, Bastien.»
- 🟢 · ✅ e012-1: `fact` Exerce la profession de designer depuis huit ans. — «Je suis designer depuis huit ans.»
- ⚪ · ➕ unmatched: `event` A bu une bière tiède au bureau avant de rentrer. — «Bref, j'ai bu une bière tiède et je suis rentrée.»

### e016 (test, fr, 278 chars, 14.7s)
- ⚪ · ➕ unmatched: `experience` A tenu les genoux. — «Les genoux ont tenu.»
- 🟢 · ✅ e016-2: `decision` Veut s'inscrire à une course de 10 km en octobre. — «Je veux m'inscrire à une course de 10 km en octobre, ça me ferait un objectif.»
- 🕳️ missed e016-1: A couru 8 km en 46 minutes aux Buttes-Chaumont.

### e017 (test, en, 277 chars, 14.0s)
- 👥 about someone else (no statement): «He's been at the port authority in Marseille for six years and says he's thinking of quitting to open a bike repair shop.»
- 👥 about someone else (no statement): «He's been fixing bikes for friends in his garage forever, so it's not crazy.»
- 🟢 · ✅ e017-2: `interpretation` Worries that her mother will be upset about her brother's plans. — «Mum will freak out though.»
- 🕳️ missed e017-1: Has a brother, Hugo.

### e018 (test, en, 259 chars, 29.6s)
- 🟢 · ✅ e018-1: `event` Started Spanish on Duolingo this morning. — «Started Spanish on Duolingo this morning!»
- 🟢 · ✅ e018-2: `reasoning` Wants to be able to order in Spanish for a trip to Mexico next spring. — «Thomas and I keep talking about going to Mexico next spring, so I want to be able to do more than point at menus.»
- 🟢 · ✅ e018-4: `preference` Plans to study Spanish for ten minutes a day. — «Ten minutes a day.»
- ⚪ · ➕ unmatched: `opinion` Finds the little owl avatar motivating. — «The little owl is weirdly motivating.»
- 🟢 · ✅ e018-3: `opinion` Thinks Duolingo might be all she needs to learn Spanish. — «Honestly I think this app might be all I need.»

### e021 (test, fr, 1718 chars, 65.7s)
- ⚪ · ➕ unmatched: `experience` A eu une journée difficile. — «Grosse journée.»
- 🟢 · ✅ e021-1: `event` A assisté à une réduction budgétaire de 20 %. — «Coupe budgétaire de 20 % sur l'ensemble des équipes produit et marketing.»
- 🟢 · ✅ e021-1: `event` A été informée d'un gel des embauches. — «Gel des embauches jusqu'à nouvel ordre.»
- 🟢 · ➕ unmatched · ❓ doubted: `event` A perdu deux collaborateurs freelance. — «Tous les contrats freelance arrêtés à la fin du mois, ce qui veut dire qu'on perd Antoine, l'illustrateur, et la rédactrice UX qui bossait avec nous depuis deux ans.»
- 🟢 · ✅ e021-5: `opinion` S'est sentée énervée par les commentaires de Bastien. — «Bastien a dit très fort que c'était « une opportunité pour se concentrer sur l'essentiel », ce qui m'a un peu énervée.»
- 🟢 · ✅ e021-4: `opinion` Doute sur la survie du projet Boussole. — «Je me demande si le projet va survivre à tout ça, vu qu'il ne rapporte rien pour l'instant.»
- 🟢 · ✅ e021-3: `event` A appris que le contrat de Noé ne sera pas renouvelé. — «Mais elle m'a dit, en me demandant de garder ça pour moi, que le contrat de Noé, notre designer junior en CDD, ne sera pas renouvelé en décembre.»
- 🟢 · ✅ e021-3 · ❓ doubted: `opinion` Déteste la position de savoir que Noé ne sera pas embauché. — «Je vais devoir le regarder dans les yeux tous les jours en sachant ça. Je déteste cette position.»
- 🕳️ missed e021-2: Son poste n'est pas menacé, d'après Sophie.

### e023 (test, en, 274 chars, 20.7s)
- 🟢 · ✅ e023-2: `event` Was rejected by Bastien for proposing a new button variant. — «Bastien rejected my new button variant for the Boussole onboarding because it 'doesn't exist in the library'.»
- 🟢 · ✅ e023-1: `opinion` Finds Bastien rigid and focused on rules for the sake of rules. — «He's so rigid. Rules for the sake of rules.»
- 🟢 · ✅ e023-1: `opinion` Does not expect to enjoy working with Bastien. — «I don't think I'm going to enjoy working with him.»

### e026 (test, mixed, 129 chars, 13.4s)
- ⚪ · ➕ unmatched: `experience` Se sent dans l'incertitude face aux rumeurs. — «Rumeurs partout, nobody knows anything.»
- ⚪ · ➕ unmatched: `experience` A mangé sa salade en silence. — «J'ai mangé ma salade en silence.»

### e040 (test, en, 137 chars, 18.5s)
- 🟢 · ✅ e040-1: `preference` Considers her ten minutes at the café her favourite. — «My favourite ten minutes of the day.»
- 🟢 · ✅ e040-1: `preference` Drinks an afternoon matcha latte at Kissa. — «Afternoon matcha latte at Kissa, the tiny café downstairs from the office.»
- 🟢 · ➕ unmatched: `preference` Prefers matcha latte to coffee. — «At least it's not coffee.»

### e041 (test, fr, 304 chars, 25.9s)
- 🟢 · ✅ e041-4: `experience` Trouve que ses nuits s'aggravent. — «Les nuits sont de pire en pire.»
- 🟢 · ✅ e041-1: `experience` Se réveille entre 4h et 4h30 et ne peut pas se rendormir. — «Je me réveille toujours entre 4h et 4h30, et impossible de me rendormir.»
- 🟢 · ✅ e041-3: `event` A placé le téléphone dans la cuisine ce soir. — «On a mis le téléphone dans la cuisine ce soir.»
- 🟢 · ✅ e041-2: `reasoning` Pense que le stress du travail est la cause. — «Je pense que c'est le stress du boulot.»

### e044 (test, en, 267 chars, 30.5s)
- 🔴 · ➕ unmatched · ❓ doubted: `experience` Told Thomas she did only 'yo como una manzana' in Spanish. — «I tried to tell Thomas what I did today in Spanish and only managed 'yo como una manzana'.»
- 🟢 · ✅ e044-2: `fact` Maintains a 12-day Duolingo streak. — «Duolingo streak: 12 days.»
- 🟢 · ✅ e044-2: `opinion` Thinks she can speak zero sentences in Spanish. — «I can actually speak: zero sentences.»
- 🟢 · ✅ e044-1: `opinion` Feels the app rewards showing up rather than learning. — «It rewards me for showing up, not for learning.»
- 🟢 · ✅ e044-1: `interpretation` Is starting to think the app is a game rather than a teacher. — «I'm starting to think this app is a game, not a teacher.»

### e054 (test, en, 404 chars, 23.9s)
- 🟢 · ✅ e054-1: `event` Had a long talk with Thomas about Lyon. — «Long talk with Thomas about Lyon tonight, the real one.»
- 👥 about someone else (no statement): «He was calmer than last week.»
- 👥 about someone else (no statement): «He explained that for a teacher, moving isn't just quitting: he'd have to ask for a 'mutation' to the Lyon académie, and with his points it could take years.»
- 👥 about someone else (no statement): «Or he'd have to take unpaid leave and do supply teaching.»
- 👥 about someone else (no statement): «He said 'I'm not saying no, I'm saying it costs me more than it costs you.'»
- 🟢 · ✅ e054-1 · ❓ doubted: `opinion` Hates that Thomas's situation is more costly than hers. — «That's true and I hate it.»

### e062 (test, fr, 449 chars, 28.7s)
- 🟢 · ✅ e062-2: `experience` A marché à la place de courir. — «On a marché, pas couru (Thomas dit que la course c'est « mon truc à moi »).»
- 🟢 · ✅ e062-3: `experience` A évité de parler de Lyon volontairement. — «On n'a pas parlé de Lyon une seule fois. C'était volontaire et c'était bien.»
- 🟢 · ✅ e062-1: `event` A fait une randonnée de 14 km avec Thomas. — «Grande randonnée en forêt de Fontainebleau avec Thomas : 14 km autour des gorges d'Apremont.»
- ⚪ · ➕ unmatched: `event` A pique-niqué avec des sandwichs, des pommes et du thé. — «On a pique-niqué sur un gros rocher plat : sandwichs comté-cornichons, pommes, thermos de thé.»

### e069 (test, mixed, 384 chars, 39.2s)
- 🟢 · ✅ e069-1: `event` A fait son premier tandem d'espagnol avec Mateo. — «Premier tandem d'espagnol tonight with Mateo, un mec de Valence qui veut améliorer son français.»
- 🟢 · ➕ unmatched: `event` S'est retrouvée avec Mateo dans un café à Oberkampf pour 45 minutes en espagnol et 45 minutes en français. — «On s'est retrouvés dans un café à Oberkampf : 45 min en espagnol, 45 min en français.»
- 🟢 · ✅ e069-2: `experience` A parlé plus en une heure qu'en trois semaines de Duolingo. — «J'ai plus parlé en une heure qu'en trois semaines de Duolingo.»
- 🟢 · ➕ unmatched · ❓ doubted: `event` A corrigé gentiment Mateo et a corrigé son « je suis excité ». — «He corrected me gently, I corrected his « je suis excité » (lol).»
- 🟢 · ✅ e069-2: `opinion` Trouve le tandem beaucoup mieux que l'application. — «This is SO much better than the app.»
- 🟢 · ✅ e069-1: `decision` Planifie de recommencer le tandem la semaine prochaine. — «On recommence la semaine prochaine.»

### e071 (test, en, 186 chars, 10.8s)
- 👥 about someone else (no statement): «One of his students wrote an essay about the Commune that made him tear up.»
- 🟢 · ✅ e071-1: `opinion` Appreciates Thomas's passion for his profession. — «I love when he loves his job.»

### e075 (test, fr, 553 chars, 33.5s)
- 🔴 · ✅ e075-4: `decision` Veut une augmentation de salaire, un poste de lead, une entreprise qui investit, des loyers plus bas, que Léa parte, et se déplacer vers Marseille, Hugo et la Croix-Rousse. — «POUR : +10k de salaire ; un vrai poste de lead avec une équipe ; une boîte qui investit au lieu de couper ; des loyers plus bas (en théorie) ; Léa part de toute façon ; Marseille et Hugo à 1h40 de train ; la Croix-Rousse.»
- 🔴 · ✅ e075-1, e075-2, e075-5: `reasoning` Peut craindre la mutation de Thomas, Inès, l'atelier de poterie avec Mireille, son parcours de course, et recommencer socialement à 34 ans. — «CONTRE : Thomas et sa mutation qui peut prendre des années ; Inès ; l'atelier de poterie et Mireille ; mon parcours de course ; recommencer de zéro socialement à 34 ans ; partir peut-être pour fuir le boulot plutôt que pour aller vers quelque chose.»
- 🟢 · ✅ e075-1 · ❓ doubted: `interpretation` Trouve l'idée de partir pour fuir le travail plutôt que d'aller vers quelque chose particulièrement dérangeante. — «Le dernier point est celui qui me dérange le plus.»

### e080 (test, fr, 137 chars, 3.3s)

### e090 (test, en, 366 chars, 28.4s)
- 🔴 · ✅ e090-2 · ❓ doubted: `idea` Plans to move to Lyon. — «He said that if I really want Lyon, he'll follow, take a year of unpaid leave if needed, and figure it out.»
- 👥 about someone else (no statement): «But that he'd be sad, and he didn't want to hide it.»
- 🟢 · ✅ e090-1: `opinion` Does not want Thomas to sacrifice anything. — «I said I didn't want him to sacrifice anything.»
- 👥 about someone else (no statement): «He said 'that's what couples do sometimes'.»
- ⚪ · ➕ unmatched: `event` Did not decide anything before going to bed. — «We went to bed without deciding anything.»
- 🟢 · ✅ e090-3: `interpretation` Reflects on Thomas's expression. — «I keep thinking about the face he made.»

### e096 (test, fr, 55 chars, 3.2s)

### e101 (test, fr, 399 chars, 34.4s)
- 🟢 · ✅ e101-1: `event` A offert deux mugs bleus de l'atelier à Thomas. — «Je lui ai offert les deux mugs bleus de l'atelier.»
- ❌ dropped (this memory was not kept: its quote is not in the entry): `event` A été reconnue par Thomas comme étant l'auteure des mugs. — «Il a reconnu tout de suite que c'était moi qui les avais faits.»
- ❌ dropped (this memory was not kept: its quote is not in the entry): `event` A vu Thomas boire son café dans les deux mugs en même temps pour lui faire rire. — «Il a bu son café dans les deux en même temps pour me faire rire.»
- ⚪ · ➕ unmatched: `event` A dîné au restaurant géorgien de la rue de la Fontaine-au-Roi avec Thomas. — «Dîner au restaurant géorgien de la rue de la Fontaine-au-Roi : khatchapouri, khinkalis, un vin orange très bizarre.»
- 🟢 · ➕ unmatched: `event` A reçu de Thomas l'assurance que cette année avait été belle. — «Il m'a dit « quelle que soit ta décision, cette année était belle ».»

### e104 (test, fr, 1605 chars, 51.8s)
- 🔴 · ✅ e104-3: `reasoning` Trouve que la stagnation salariale et l'arrêt de projets la poussent à quitter Lyon. — «Ce qui me pousse vers Lyon, honnêtement, c'est surtout ce qui ne va pas ici : les coupes, Boussole en pause, le salaire gelé, la sensation de stagner.»
- 🟢 · ✅ e104-1: `decision` A refusé l'offre d'emploi d'Orsa. — «Donc voilà ce que j'ai décidé : je refuse l'offre d'Orsa.»
- 🟢 · ✅ e104-4: `decision` Veut que son maintien dans l'entreprise soit un choix volontaire et non une résignation. — «Si je reste, je veux que ce soit un choix et pas une résignation.»
- 🟢 · ✅ e104-2: `decision` Planifie de demander un rendez-vous lundi pour négocier 80 % de son temps complet avec des vendredis libres. — «Et lundi, je demande un rendez-vous à Sophie pour lui proposer de passer à 80 %, avec mes vendredis libres, pour avoir du temps pour la poterie, l'espagnol et peut-être des projets perso.»
- 🟢 · ✅ e104-1 · ❓ doubted: `event` A envoyé un email à Julien à 10h58 avant de pouvoir réviser sa décision. — «J'ai écrit le mail à Julien et je l'ai envoyé à 10h58, avant de pouvoir changer d'avis.»
- 👥 about someone else (no statement): «Il m'a répondu vingt minutes plus tard : « Dommage pour nous, mais je comprends. La porte reste ouverte. »»

### e113 (test, en, 1774 chars, 44.0s)
- ⚪ · ✅ e113-1: `interpretation` Finds the correlation between late-afternoon matcha lattes and early morning insomnia ridiculous. — «The pattern is ridiculous once you see it. Every day I bought a matcha latte after 3pm, I woke up between 3:50 and 4:30.»
- 🔴 · ➕ unmatched: `event` Lied to Léa about her caffeine consumption habits. — «I had literally told Léa I was 'sage'.»
- 🟢 · ✅ e113-2: `decision` Decided to stop consuming caffeine after 2pm starting last Thursday. — «So I stopped. No caffeine after 2pm, starting last Thursday.»
- ⚪ · ➕ unmatched: `event` Experienced headaches and irritability during the onboarding workshop in the first two days of the change. — «The first two days I had a headache and was grumpy in the onboarding workshop.»
- ⚪ · ➕ unmatched: `event` Sent Léa a screenshot of the sleep graph and received a reply about her own bill. — «I texted Léa a screenshot of the graph and she replied 'je t'envoie ma facture'.»
- 🕳️ missed e113-3: Has slept through until about 6am since stopping.

### e114 (test, mixed, 145 chars, 15.7s)
- ⚪ · ➕ unmatched: `experience` A reçu un café apporté par Bastien sans avoir demandé. — «Bastien m'a apporté un café sans que je demande.»
- 🟢 · ✅ e114-1: `experience` A refusé le café pour éviter la caféine l'après-midi. — «I said no thanks, plus de caféine l'après-midi.»
- 👥 about someone else (no statement): «Il a fait une tête.»

### e115 (test, fr, 97 chars, 18.8s)
- 🟢 · ✅ e115-1: `preference` Remplace le matcha de 16h par une tisane verveine. — «Remplacé le matcha de 16h par une tisane verveine.»
- ⚪ · ➕ unmatched · ❓ doubted: `experience` Est l'objet de moqueries de ses collègues. — «Les collègues se moquent de moi.»
- 🔴 · ✅ e115-2: `interpretation` Se repose en dormant. — «Je dors, moi.»

### e125 (test, mixed, 275 chars, 17.3s)
- ❌ dropped (this memory was not kept: its quote is not in the entry): `experience` A dormi d'une traite pendant quatre jours. — «J'ai dormi d'une traite every single night.»
- ❌ dropped (this memory was not kept: its quote is not in the entry): `interpretation` Pense à un logo composé d'une roue et d'une vague. — «Hugo's logo déjà dans ma tête : une roue, une vague.»
- 👥 about someone else (no statement): «Mme Benali a laissé un mot : « elle a mangé une olive, désolée ».»
- 🕳️ missed e125-1: A dormi d'une traite chaque nuit à Marseille, sans matcha.
- 🕳️ missed e125-2: A déjà une idée pour le logo d'Hugo : une roue, une vague.

### e130 (test, en, 354 chars, 28.3s)
- 🔴 · ✅ e130-3 · ❓ doubted: `experience` Spoke with Mateo for 30 minutes about their families entirely in Spanish without checking her phone. — «We talked for 30 minutes about our families, entirely in Spanish, and I only checked my phone once.»
- 🟢 · ✅ e130-1: `decision` Cancelled her Duolingo Super subscription after the conversation. — «Came home and cancelled my Duolingo Super subscription.»
- 🟢 · ✅ e130-1: `opinion` Feels sad for the owl but believes real conversation is far superior to language apps. — «I'm a bit sad for the owl but real conversation beats the app by miles.»
- 👥 about someone else (no statement): «Mateo goes back to Valencia for good in mid-December.»
- 🟢 · ✅ e130-2: `decision` Plans to find another tandem partner. — «Need to find another tandem partner.»

### e132 (test, fr, 150 chars, 15.6s)
- 🟢 · ✅ e132-1: `experience` A dessiné des roues et des vagues à côté de Thomas. — «J'ai dessiné des roues et des vagues à côté de lui.»
- ⚪ · ➕ unmatched · ❓ doubted: `experience` A vu Pistache s'asseoir sur ses deux dessins. — «Pistache s'est assise sur nos deux travaux.»
- 👥 about someone else (no statement): «Thomas corrige encore des copies.»

### e133 (test, en, 1669 chars, 38.9s)
- 🟢 · ➕ unmatched: `experience` Was extremely nervous about the meeting. — «I was so nervous I'd rewritten the sentence nine times.»
- 👥 about someone else (no statement): «Her shoulders dropped about ten centimetres.»
- 🟢 · ➕ unmatched: `event` Explained she would stay at the company but with different terms. — «I said no, I'd already declined, and that I wanted to stay, but differently.»
- 👥 about someone else (no statement): «Then she said she had to check with HR but that she would push for it.»
- 👥 about someone else (no statement): «She came back at 4pm. Approved. 80% from January 4th, Fridays off, salary prorated, and she wants me to keep leading the critique sessions.»
- ⚪ · ➕ unmatched: `experience` Expressed gratitude repeatedly. — «I said thank you about fifteen times.»
- 🟢 · ✅ e133-3: `interpretation` Was deeply relieved and emotional about Noé's contract extension. — «So Noé stays, at least until June. I almost cried in the corridor. That secret had been sitting on my chest since September.»
- 🕳️ missed e133-1: Got a 80% schedule approved from January 4th, with Fridays off.
- 🕳️ missed e133-2: Keeps leading the design critique sessions.

### e137 (test, en, 301 chars, 27.1s)
- 🟢 · ✅ e137-3: `experience` Ran 10 km in the rain along the canal. — «Ran 10 km in the rain this morning along the canal.»
- 🟢 · ✅ e137-1 · ❓ doubted: `experience` Felt a sharp pain on the outside of her left knee at km 7. — «Felt great until km 7, then a sharp pain on the outside of my left knee.»
- 🟢 · ✅ e137-1 · ❓ doubted: `interpretation` Thinks Léa is a saint for sending a text on a Sunday morning. — «Probably the IT band, Léa says (by text, on a Sunday morning, she's a saint).»
- 🟢 · ✅ e137-2: `decision` Decided to stop running for at least a week. — «Decided: no running for at least a week. Walking only. Ice and stretching.»

### e143 (test, en, 548 chars, 29.7s)
- 🟢 · ➕ unmatched: `opinion` Thought Bastien was rigid and that she would never enjoy working with him. — «I said in September he was rigid and that I'd never enjoy working with him.»
- 🟢 · ✅ e143-1: `event` Had the best working session of the year with Bastien. — «Today we paired for three hours on the onboarding components and it was the best working session I've had all year.»
- 👥 about someone else (no statement): «He added my 6px radius to the library as a token, with my name in the description.»
- 👥 about someone else (no statement): «He also defended my work in October when nobody else did.»
- 🟢 · ✅ e143-2: `interpretation` Believes that being rigid on the surface is not the same as being closed. — «Lesson: rigid on the surface isn't the same as closed.»

### e145 (test, fr, 146 chars, 12.0s)
- 🟢 · ✅ e145-1: `experience` Travaille sur le logo de Hugo. — «Thomas corrige ses copies, moi je finis le logo de Hugo.»
- 👥 about someone else (no statement): «Pistache dort sur les copies, évidemment.»

### e148 (test, en, 318 chars, 36.2s)
- 🟢 · ✅ e148-1: `decision` Plans a two-week trip to Mexico in April. — «Mexico is happening.»
- 🟢 · ✅ e148-1, e148-3: `decision` Plans to visit Mexico City and then Oaxaca from April 11 to 26. — «Two weeks in April, during his spring holidays, April 11 to 26: Mexico City first, then Oaxaca.»
- 🟢 · ✅ e148-1: `event` Booked flights for 740 euros each with a stopover in Madrid. — «We booked the flights before we could chicken out, 740 € each with a stopover in Madrid.»
- 🟢 · ✅ e148-2: `reasoning` Feels that her Spanish skills are now under pressure. — «Now my Spanish has a deadline.»
- 🟢 · ✅ e148-2: `decision` Plans to find a new tandem before Mateo leaves. — «Need to find a new tandem before Mateo leaves.»
