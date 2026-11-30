# Memory extraction: qwen3.5-4b-q4_k_m/memories-v6

36 entries, 117 proposals about the user, 0 errors, 27.0s per entry (max 89.5s).

| Measure | Result |
| --- | --- |
| Core memories found (recall) | 45/51 (88%) |
| … dev | 4/5 (80%) |
| … test | 41/46 (89%) |
| … fr | 19/21 (90%) |
| … en | 22/24 (92%) |
| … mixed | 4/6 (67%) |
| … long | 11/12 (92%) |
| Core memories found by an accurate statement (hand-graded) | 43/51 (84%) |
| Kept proposals: accurate (hand-graded) | 79/111 (71%) |
| Kept proposals: true but trivial | 22/111 (20%) |
| Kept proposals: wrong | 10/111 (9%) |
| Optional memories found | 22/35 (63%) |
| Dropped: quote not in the entry | 6/117 (5%) |
| Kept proposals grounded in a gold passage | 78/111 (70%) |
| Kind agrees with gold (grounded only) | 56/78 (72%) |
| Misattributed (trap fired) | 1/111 (1%) |
| Wrong language | 0/111 (0%) |
| First person or "the user" | 0/111 (0%) |
| Kept on entries with nothing to remember | 2 |

## The check (flags, does not drop)

| Measure | Result |
| --- | --- |
| Doubted | 20/111 (18%) |
| … wrong proposals doubted (caught) | 7/10 (70%) |
| … trivial proposals doubted | 7/22 (32%) |
| … accurate proposals doubted | 6/79 (8%) |
| Wrong among doubted | 7/20 (35%) |
| Wrong among not doubted | 3/91 (3%) |

## Labels (prompt v6)

Marked as about someone else (no statement): 23. Status: did 53, feels_or_thinks 40, habit 11, wants_or_plans 13.

## Details

Hand grades: 🟢 accurate · ⚪ trivial · 🔴 wrong

✅ grounded in gold · ➕ not in gold (read it: extra or wrong) · 🕳️ missed core memory

### e001 (dev, fr, 391 chars, 17.1s)
- 👥 about someone else (no statement): «Pistache boude depuis qu'on est revenus de Bretagne, elle dort sur le pull de Thomas et refuse de me regarder.»
- 🟢 · ✅ e001-1: `idea` Veut tenir le journal tous les jours cette année. — «J'ai envie de tenir ce journal tous les jours cette année, au moins quelques lignes.»
- 🟢 · ✅ e001-2, e001-3: `idea` Veut mieux dormir, reprendre la poterie, courir régulièrement et arrêter de dire oui au travail. — «Objectifs flous : mieux dormir, reprendre la poterie, courir régulièrement, et arrêter de dire oui à tout au boulot.»

### e002 (dev, en, 127 chars, 9.1s)
- ⚪ · ➕ unmatched: `opinion` Is surprised that the holidays are over. — «Can't believe the holidays are over.»
- 👥 about someone else (no statement): «Thomas is already grading his first batch of essays on the kitchen table, red pen and all.»

### e003 (dev, fr, 113 chars, 8.7s)
- 🔴 · ➕ unmatched · ⚠️ misattributed? (the cat knocked the basil over) · ❓ doubted: `fact` A encore fait tomber le basilic de l'étagère en la regardant droit dans les yeux. — «Pistache a encore fait tomber le basilic de l'étagère en me regardant droit dans les yeux.»

### e005 (dev, fr, 75 chars, 15.5s)
- 🟢 · ✅ e005-1: `experience` Se réveille à 4h10. — «Réveillée à 4h10.»
- ❌ dropped (this memory was not kept: its quote is not in the entry): `experience` Se réveille à 4h10 chaque jour. — «Encore.»
- 🔴 · ➕ unmatched · ❓ doubted: `opinion` Trouve le plafond intéressant à 4h10. — «Le plafond est très intéressant à cette heure-là.»

### e010 (dev, fr, 213 chars, 11.3s)
- 👥 about someone else (no statement): «Lyon ? Et tu ferais quoi, tu mangerais des quenelles tous les soirs ?»
- ⚪ · ➕ unmatched · ❓ doubted: `event` A mangé des pâtes au pesto au lieu de parler de Lyon. — «On est passés à autre chose. Pâtes au pesto, série, dodo.»
- 🕳️ missed e010-1: A parlé à Thomas du message de la recruteuse pour un poste à Lyon.

### e012 (test, mixed, 251 chars, 23.2s)
- ⚪ · ➕ unmatched: `event` A été expliquée pendant vingt minutes que chaque espacement doit être un multiple de 4 par Bastien. — «Bastien, le nouveau lead design system, m'a expliqué pendant vingt minutes why every spacing must be a multiple of 4.»
- ⚪ · ✅ e012-2 · ❓ doubted: `opinion` Estime que Bastien ignore qu'elle sait déjà cela. — «Genre, je sais, Bastien.»
- 🟢 · ✅ e012-1: `fact` Est designer depuis huit ans. — «Je suis designer depuis huit ans.»
- ⚪ · ➕ unmatched: `event` A bu une bière tiède et est rentrée. — «j'ai bu une bière tiède et je suis rentrée.»

### e016 (test, fr, 278 chars, 13.4s)
- ⚪ · ➕ unmatched: `experience` A tenu les genoux. — «Les genoux ont tenu.»
- 🟢 · ✅ e016-2: `decision` Veut s'inscrire à une course de 10 km en octobre. — «Je veux m'inscrire à une course de 10 km en octobre, ça me ferait un objectif.»
- 🕳️ missed e016-1: A couru 8 km en 46 minutes aux Buttes-Chaumont.

### e017 (test, en, 277 chars, 12.8s)
- 👥 about someone else (no statement): «He's been at the port authority in Marseille for six years and says he's thinking of quitting to open a bike repair shop.»
- 👥 about someone else (no statement): «He's been fixing bikes for friends in his garage forever, so it's not crazy.»
- 🟢 · ✅ e017-2 · ❓ doubted: `interpretation` Worries that her mother will be upset about her brother's plans. — «Mum will freak out though.»
- 🕳️ missed e017-1: Has a brother, Hugo.

### e018 (test, en, 259 chars, 23.0s)
- 🟢 · ✅ e018-1: `event` Started Spanish on Duolingo this morning. — «Started Spanish on Duolingo this morning!»
- 🟢 · ✅ e018-2: `reasoning` Wants to be able to order food in Spanish for a trip to Mexico next spring. — «Thomas and I keep talking about going to Mexico next spring, so I want to be able to do more than point at menus.»
- 🟢 · ✅ e018-4: `preference` Plans to study Spanish for ten minutes a day. — «Ten minutes a day.»
- 🟢 · ✅ e018-3: `opinion` Thinks the Duolingo app might be sufficient for learning Spanish. — «Honestly I think this app might be all I need.»

### e021 (test, fr, 1718 chars, 89.5s)
- ⚪ · ➕ unmatched: `event` A assisté à une réunion d'entreprise avec des employés à Nantes en visio. — «Grosse journée. All-hands à 10h, toute la boîte dans la grande salle, même les gens de Nantes en visio.»
- ⚪ · ➕ unmatched · ❓ doubted: `interpretation` A compris que les mauvaises nouvelles allaient suivre les bonnes nouvelles. — «Le CEO a commencé par les bonnes nouvelles — le nombre d'utilisateurs actifs qui monte, le nouveau partenariat avec la banque — et là tout le monde a compris que les mauvaises allaient suivre.»
- 🟢 · ✅ e021-1: `event` A connu une réduction budgétaire de 20 % sur les équipes produit et marketing. — «Coupe budgétaire de 20 % sur l'ensemble des équipes produit et marketing.»
- 🟢 · ✅ e021-1: `event` A connu un gel des embauches. — «Gel des embauches jusqu'à nouvel ordre.»
- 🟢 · ➕ unmatched · ❓ doubted: `event` A perdu Antoine l'illustrateur et la rédactrice UX qui travaillait avec elle depuis deux ans. — «Tous les contrats freelance arrêtés à la fin du mois, ce qui veut dire qu'on perd Antoine, l'illustrateur, et la rédactrice UX qui bossait avec nous depuis deux ans.»
- 🟢 · ✅ e021-5: `interpretation` A été énervée par les propos de Bastien. — «Bastien a dit très fort que c'était « une opportunité pour se concentrer sur l'essentiel », ce qui m'a un peu énervée.»
- 🟢 · ➕ unmatched: `event` A passé l'après-midi à faire semblant de travailler sur le projet Boussole. — «J'ai passé l'après-midi à faire semblant de travailler sur les écrans de Boussole. Impossible de me concentrer.»
- 🔴 · ➕ unmatched: `event` A cru que Sophie lui demandait de passer dans la petite salle. — «Sophie m'a demandé de passer dans la petite salle. J'ai cru que c'était pour moi, j'avais le cœur qui tapait.»
- 🟢 · ✅ e021-2: `interpretation` A été rassurée par Sophie concernant son poste. — «En fait elle voulait me rassurer : mon poste n'est pas menacé, l'équipe design n'est pas touchée « pour l'instant ».»
- 🟢 · ✅ e021-3: `event` A appris que le contrat de Noé, le designer junior en CDD, ne serait pas renouvelé en décembre. — «Mais elle m'a dit, en me demandant de garder ça pour moi, que le contrat de Noé, notre designer junior en CDD, ne sera pas renouvelé en décembre.»
- 🟢 · ✅ e021-3: `interpretation` Déteste la position de savoir que Noé ne sera pas renouvelé. — «Je vais devoir le regarder dans les yeux tous les jours en sachant ça. Je déteste cette position.»

### e023 (test, en, 274 chars, 19.0s)
- 🟢 · ✅ e023-2: `event` Was rejected by Bastien for a new button variant. — «Bastien rejected my new button variant for the Boussole onboarding because it 'doesn't exist in the library'.»
- 🟢 · ✅ e023-1: `opinion` Finds Bastien rigid and focused on rules for the sake of rules. — «He's so rigid. Rules for the sake of rules.»
- 🟢 · ✅ e023-1: `opinion` Does not think she will enjoy working with him. — «I don't think I'm going to enjoy working with him.»

### e026 (test, mixed, 129 chars, 16.9s)
- ⚪ · ➕ unmatched · ❓ doubted: `interpretation` Est dans l'attente d'informations sur les licenciements. — «Rumeurs partout, nobody knows anything.»
- 🔴 · ✅ e026-1 · ❓ doubted: `event` A dîné avec l'équipe. — «Lunch avec l'équipe : everyone's talking about the cuts.»
- ⚪ · ➕ unmatched: `event` A mangé sa salade en silence. — «J'ai mangé ma salade en silence.»

### e040 (test, en, 137 chars, 17.3s)
- 🟢 · ✅ e040-1: `preference` Considers the ten minutes spent at Kissa her favourite. — «My favourite ten minutes of the day.»
- 🟢 · ✅ e040-1: `preference` Drinks a matcha latte at Kissa in the afternoon. — «Afternoon matcha latte at Kissa, the tiny café downstairs from the office.»
- 🟢 · ➕ unmatched: `preference` Prefers matcha latte to coffee. — «At least it's not coffee.»

### e041 (test, fr, 304 chars, 26.4s)
- 🟢 · ✅ e041-4: `experience` Trouve ses nuits de plus en plus difficiles. — «Les nuits sont de pire en pire.»
- 🟢 · ✅ e041-1: `experience` Se réveille entre 4h et 4h30 et ne parvient pas à se rendormir. — «Je me réveille toujours entre 4h et 4h30, et impossible de me rendormir.»
- 🟢 · ✅ e041-3: `event` A placé le téléphone dans la cuisine ce soir. — «On a mis le téléphone dans la cuisine ce soir.»
- 🟢 · ✅ e041-2: `reasoning` Attribue ses troubles du sommeil au stress du travail. — «Je pense que c'est le stress du boulot.»

### e044 (test, en, 267 chars, 24.1s)
- 🔴 · ➕ unmatched · ❓ doubted: `experience` Told Thomas she did only 'yo como una manzana' in Spanish. — «I tried to tell Thomas what I did today in Spanish and only managed 'yo como una manzana'.»
- 🟢 · ✅ e044-2: `fact` Maintains a 12-day Duolingo streak. — «Duolingo streak: 12 days.»
- 🟢 · ✅ e044-2: `opinion` Believes she can speak zero sentences in Spanish. — «I can actually speak: zero sentences.»
- 🟢 · ✅ e044-1: `opinion` Feels the app rewards showing up rather than learning. — «It rewards me for showing up, not for learning.»

### e054 (test, en, 404 chars, 28.0s)
- 🟢 · ✅ e054-1: `event` Had a long talk with Thomas about Lyon tonight. — «Long talk with Thomas about Lyon tonight, the real one.»
- 👥 about someone else (no statement): «He was calmer than last week.»
- 👥 about someone else (no statement): «He explained that for a teacher, moving isn't just quitting: he'd have to ask for a 'mutation' to the Lyon académie, and with his points it could take years.»
- 👥 about someone else (no statement): «Or he'd have to take unpaid leave and do supply teaching.»
- 👥 about someone else (no statement): «He said 'I'm not saying no, I'm saying it costs me more than it costs you.'»
- 🔴 · ✅ e054-1: `opinion` Thinks Thomas's situation is true and hates it. — «That's true and I hate it.»

### e062 (test, fr, 449 chars, 29.0s)
- 🟢 · ✅ e062-2: `experience` A marché à la place de courir lors de la randonnée. — «On a marché, pas couru (Thomas dit que la course c'est « mon truc à moi »).»
- 🟢 · ✅ e062-3: `experience` A évité de parler de Lyon volontairement et a trouvé cela agréable. — «On n'a pas parlé de Lyon une seule fois. C'était volontaire et c'était bien.»
- 🟢 · ✅ e062-1: `event` A fait une randonnée de 14 kilomètres avec Thomas dans la forêt de Fontainebleau. — «Grande randonnée en forêt de Fontainebleau avec Thomas : 14 km autour des gorges d'Apremont.»

### e069 (test, mixed, 384 chars, 47.9s)
- 🟢 · ✅ e069-1: `event` A fait son premier tandem d'espagnol avec Mateo. — «Premier tandem d'espagnol tonight with Mateo, un mec de Valence qui veut améliorer son français.»
- 🟢 · ➕ unmatched: `event` S'est retrouvée avec Mateo dans un café à Oberkampf pour 45 minutes en espagnol et 45 minutes en français. — «On s'est retrouvés dans un café à Oberkampf : 45 min en espagnol, 45 min en français.»
- 🟢 · ✅ e069-2: `experience` A parlé plus en une heure qu'en trois semaines avec Duolingo. — «J'ai plus parlé en une heure qu'en trois semaines de Duolingo.»
- 🟢 · ➕ unmatched · ❓ doubted: `event` A corrigé Mateo gentiment après qu'il l'ait corrigé. — «He corrected me gently, I corrected his « je suis excité » (lol).»
- 🟢 · ✅ e069-2: `opinion` Trouve le tandem beaucoup mieux que l'application. — «This is SO much better than the app.»
- 🟢 · ✅ e069-1: `decision` Planifie de recommencer le tandem la semaine prochaine. — «On recommence la semaine prochaine.»

### e071 (test, en, 186 chars, 12.6s)
- 👥 about someone else (no statement): «One of his students wrote an essay about the Commune that made him tear up.»
- 🟢 · ✅ e071-1: `opinion` Appreciates when Thomas loves his job. — «I love when he loves his job.»

### e075 (test, fr, 553 chars, 37.8s)
- 🔴 · ✅ e075-4: `decision` Veut une augmentation de salaire, un poste de lead, une entreprise qui investit, des loyers plus bas, la départ de Léa, la proximité de Marseille et Hugo, et la Croix-Rousse. — «+10k de salaire ; un vrai poste de lead avec une équipe ; une boîte qui investit au lieu de couper ; des loyers plus bas (en théorie) ; Léa part de toute façon ; Marseille et Hugo à 1h40 de train ; la Croix-Rousse.»
- 🔴 · ✅ e075-1, e075-2, e075-5 · ❓ doubted: `reasoning` Peut avoir peur de Thomas, sa mutation, Inès, l'atelier de poterie, Mireille, son parcours de course, de recommencer de zéro socialement à 34 ans, et de partir pour fuir le travail. — «Thomas et sa mutation qui peut prendre des années ; Inès ; l'atelier de poterie et Mireille ; mon parcours de course ; recommencer de zéro socialement à 34 ans ; partir peut-être pour fuir le boulot plutôt que pour aller vers quelque chose.»
- ⚪ · ✅ e075-1: `interpretation` Trouve le dernier point le plus dérangeant. — «Le dernier point est celui qui me dérange le plus.»

### e080 (test, fr, 137 chars, 3.0s)

### e090 (test, en, 366 chars, 26.4s)
- 🔴 · ✅ e090-2 · ❓ doubted: `idea` Plans to move to Lyon. — «He said that if I really want Lyon, he'll follow, take a year of unpaid leave if needed, and figure it out.»
- 👥 about someone else (no statement): «But that he'd be sad, and he didn't want to hide it.»
- 🟢 · ✅ e090-1: `opinion` Does not want Thomas to sacrifice anything. — «I said I didn't want him to sacrifice anything.»
- 👥 about someone else (no statement): «He said 'that's what couples do sometimes'.»
- ⚪ · ➕ unmatched: `event` Went to bed without deciding anything. — «We went to bed without deciding anything.»
- 🟢 · ✅ e090-3: `interpretation` Keeps thinking about the face Thomas made. — «I keep thinking about the face he made.»

### e096 (test, fr, 55 chars, 2.9s)

### e101 (test, fr, 399 chars, 40.5s)
- 🟢 · ✅ e101-1: `event` A offert deux mugs bleus de l'atelier à Thomas. — «Je lui ai offert les deux mugs bleus de l'atelier.»
- ❌ dropped (this memory was not kept: its quote is not in the entry): `event` A été reconnue par Thomas comme étant l'auteure des mugs. — «Il a reconnu tout de suite que c'était moi qui les avais faits.»
- ❌ dropped (this memory was not kept: its quote is not in the entry): `event` A vu Thomas boire son café dans les deux mugs en même temps pour lui faire rire. — «Il a bu son café dans les deux en même temps pour me faire rire.»
- ⚪ · ➕ unmatched: `event` A dîné avec Thomas au restaurant géorgien de la rue de la Fontaine-au-Roi. — «Dîner au restaurant géorgien de la rue de la Fontaine-au-Roi : khatchapouri, khinkalis, un vin orange très bizarre.»
- 🟢 · ➕ unmatched: `event` A reçu de Thomas l'assurance que cette année avait été belle. — «Il m'a dit « quelle que soit ta décision, cette année était belle ».»

### e104 (test, fr, 1605 chars, 64.5s)
- 🟢 · ✅ e104-3: `opinion` Trouve que le gel du salaire et la stagnation sont les raisons principales qui l'incitent à partir. — «Ce qui me pousse vers Lyon, honnêtement, c'est surtout ce qui ne va pas ici : les coupes, Boussole en pause, le salaire gelé, la sensation de stagner.»
- 🟢 · ✅ e104-1: `decision` A refusé l'offre d'emploi d'Orsa. — «Donc voilà ce que j'ai décidé : je refuse l'offre d'Orsa.»
- 🟢 · ✅ e104-2: `decision` Planifie de demander un rendez-vous à Sophie lundi pour négocier 80 % de son temps de travail en échange de jours libres. — «Et lundi, je demande un rendez-vous à Sophie pour lui proposer de passer à 80 %, avec mes vendredis libres, pour avoir du temps pour la poterie, l'espagnol et peut-être des projets perso.»
- ⚪ · ✅ e104-1: `event` A envoyé un email à Julien à 10h58. — «J'ai écrit le mail à Julien et je l'ai envoyé à 10h58, avant de pouvoir changer d'avis.»
- 👥 about someone else (no statement): «Il m'a répondu vingt minutes plus tard : « Dommage pour nous, mais je comprends. La porte reste ouverte. »»
- 🟢 · ✅ e104-4: `opinion` Veut que son éventuel maintien dans l'entreprise soit un choix conscient et non une résignation. — «Si je reste, je veux que ce soit un choix et pas une résignation.»

### e113 (test, en, 1774 chars, 64.6s)
- ⚪ · ✅ e113-1: `interpretation` Finds the correlation between after-3pm matcha lattes and early waking ridiculous. — «The pattern is ridiculous once you see it. Every day I bought a matcha latte after 3pm, I woke up between 3:50 and 4:30.»
- ❌ dropped (this memory was not kept: its quote is not in the entry): `experience` Reviews sleep tracker data, calendar, and bank statements to analyze patterns. — «I went back through the sleep tracker data for the last six weeks and cross-checked with my calendar and my bank statements.»
- ⚪ · ➕ unmatched · ❓ doubted: `event` Sent Léa a screenshot of a sleep graph, and Léa replied with a joke about her own receipt. — «I texted Léa a screenshot of the graph and she replied 'je t'envoie ma facture'.»
- 🟢 · ✅ e113-2: `decision` Decided to stop consuming caffeine after 2pm starting last Thursday. — «So I stopped. No caffeine after 2pm, starting last Thursday.»
- ⚪ · ➕ unmatched: `experience` Experienced a headache and was grumpy during the onboarding workshop for the first two days of the change. — «The first two days I had a headache and was grumpy in the onboarding workshop.»
- 🟢 · ✅ e113-1: `interpretation` Believes the cause of her insomnia was a green drink with foam on top rather than work stress or travel. — «The cause of my insomnia wasn't Lyon, it wasn't the budget cuts, it wasn't my soul. It was a green drink with foam on top.»
- 🕳️ missed e113-3: Has slept through until about 6am since stopping.

### e114 (test, mixed, 145 chars, 17.6s)
- ⚪ · ➕ unmatched: `event` A reçu un café apporté par Bastien sans avoir demandé. — «Bastien m'a apporté un café sans que je demande.»
- 🟢 · ✅ e114-1: `event` A refusé le café pour éviter la caféine l'après-midi. — «I said no thanks, plus de caféine l'après-midi.»
- 👥 about someone else (no statement): «Il a fait une tête.»

### e115 (test, fr, 97 chars, 19.9s)
- 🟢 · ✅ e115-1: `preference` Remplace le matcha de 16h par une tisane verveine. — «Remplacé le matcha de 16h par une tisane verveine.»
- ⚪ · ➕ unmatched · ❓ doubted: `opinion` Est l'objet de moqueries de ses collègues. — «Les collègues se moquent de moi.»
- 🔴 · ✅ e115-2 · ❓ doubted: `opinion` Se sent fatiguée. — «Je dors, moi.»

### e125 (test, mixed, 275 chars, 18.0s)
- ❌ dropped (this memory was not kept: its quote is not in the entry): `experience` A dormi d'une traite pendant quatre jours. — «J'ai dormi d'une traite every single night.»
- ❌ dropped (this memory was not kept: its quote is not in the entry): `interpretation` Se souvient du logo de Hugo sous forme de roue et de vague. — «Hugo's logo déjà dans ma tête : une roue, une vague.»
- 👥 about someone else (no statement): «Pistache était en train de crier par la porte.»
- 👥 about someone else (no statement): «Mme Benali a laissé un mot : « elle a mangé une olive, désolée ».»
- 🕳️ missed e125-1: A dormi d'une traite chaque nuit à Marseille, sans matcha.
- 🕳️ missed e125-2: A déjà une idée pour le logo d'Hugo : une roue, une vague.

### e130 (test, en, 354 chars, 23.2s)
- 🟢 · ✅ e130-1: `opinion` Values real conversation over language learning apps. — «real conversation beats the app by miles»
- ⚪ · ➕ unmatched: `experience` Checked her phone only once during the conversation. — «I only checked my phone once»
- 👥 about someone else (no statement): «Mateo goes back to Valencia for good in mid-December»
- 🟢 · ✅ e130-2: `decision` Plans to find another tandem partner. — «Need to find another tandem partner»
- 🟢 · ✅ e130-1: `event` Cancelled her Duolingo Super subscription. — «Came home and cancelled my Duolingo Super subscription»

### e132 (test, fr, 150 chars, 15.0s)
- 🟢 · ✅ e132-1: `event` A dessiné des roues et des vagues à côté de Thomas. — «J'ai dessiné des roues et des vagues à côté de lui.»
- ⚪ · ➕ unmatched · ❓ doubted: `event` A vu Pistache s'asseoir sur ses deux dessins. — «Pistache s'est assise sur nos deux travaux.»
- 👥 about someone else (no statement): «Thomas corrige encore des copies.»

### e133 (test, en, 1669 chars, 69.1s)
- 🟢 · ➕ unmatched: `event` Prepared a one-page document summarizing her impact and requests for a meeting. — «I had prepared it like a client pitch: a one-page doc, my impact over the year (Boussole research, the onboarding test results, the critique sessions I started), and the request in one sentence at the top.»
- 🟢 · ➕ unmatched: `experience` Rewrote her request sentence nine times due to nervousness. — «I was so nervous I'd rewritten the sentence nine times.»
- 🟢 · ✅ e133-4: `opinion` Felt it was dishonest not to tell Sophie about the Orsa offer. — «I hadn't planned to, but it felt dishonest not to.»
- 👥 about someone else (no statement): «Her shoulders dropped about ten centimetres.»
- 🟢 · ➕ unmatched: `decision` Plans to work 80% time, four days a week, with Fridays off starting January, at a prorated salary. — «80%, four days a week, Fridays off, from January. Lower salary, of course, prorated.»
- 🟢 · ✅ e133-5: `reasoning` Explained that the arrangement is about having room to breathe rather than working less hard. — «I explained it's not about working less hard but about having room to breathe, and that if the company can't give raises right now, it can give time, which costs it less.»
- 🟢 · ✅ e133-1, e133-2: `event` Was approved to work 80% time from January 4th with Fridays off and retain leadership of critique sessions. — «She came back at 4pm. Approved. 80% from January 4th, Fridays off, salary prorated, and she wants me to keep leading the critique sessions.»
- ⚪ · ➕ unmatched: `event` Expressed gratitude about fifteen times after the approval. — «I said thank you about fifteen times.»
- 👥 about someone else (no statement): «They found budget to extend his contract until June. She told him this afternoon. So Noé stays, at least until June.»
- 🟢 · ✅ e133-3 · ❓ doubted: `interpretation` Almost cried in the corridor because a secret about Noé had been on her chest since September. — «I almost cried in the corridor. That secret had been sitting on my chest since September.»

### e137 (test, en, 301 chars, 34.6s)
- 🟢 · ✅ e137-3: `experience` Ran 10 km in the rain along the canal. — «Ran 10 km in the rain this morning along the canal.»
- 🟢 · ✅ e137-1 · ❓ doubted: `experience` Felt a sharp pain on the outside of her left knee at km 7. — «Felt great until km 7, then a sharp pain on the outside of my left knee.»
- 🟢 · ➕ unmatched: `experience` Limped for the last two km. — «Limped the last two km.»
- 🟢 · ✅ e137-1 · ❓ doubted: `reasoning` Thinks the pain is probably the IT band. — «Probably the IT band, Léa says (by text, on a Sunday morning, she's a saint).»
- 🟢 · ✅ e137-2: `decision` Plans to stop running for at least a week and walk only. — «Decided: no running for at least a week. Walking only. Ice and stretching.»

### e143 (test, en, 548 chars, 35.5s)
- 🟢 · ➕ unmatched: `opinion` Thought Bastien was rigid and that she would never enjoy working with him in September. — «I said in September he was rigid and that I'd never enjoy working with him.»
- 🟢 · ✅ e143-1: `experience` Had the best working session of the year with Bastien for three hours on onboarding components. — «Today we paired for three hours on the onboarding components and it was the best working session I've had all year.»
- 👥 about someone else (no statement): «He added my 6px radius to the library as a token, with my name in the description.»
- 👥 about someone else (no statement): «He also defended my work in October when nobody else did.»
- 🟢 · ✅ e143-2: `interpretation` Believes that being rigid on the surface is not the same as being closed. — «Lesson: rigid on the surface isn't the same as closed.»

### e145 (test, fr, 146 chars, 13.4s)
- 🟢 · ✅ e145-1: `experience` Travaille sur le logo de Hugo. — «Thomas corrige ses copies, moi je finis le logo de Hugo.»
- 👥 about someone else (no statement): «Pistache dort sur les copies, évidemment.»

### e148 (test, en, 318 chars, 40.0s)
- 🟢 · ✅ e148-1: `decision` Decided to go to Mexico. — «Mexico is happening.»
- 🟢 · ✅ e148-1, e148-3: `event` Planned a two-week trip from April 11 to 26 visiting Mexico City and Oaxaca. — «Two weeks in April, during his spring holidays, April 11 to 26: Mexico City first, then Oaxaca.»
- 🟢 · ✅ e148-1: `event` Booked flights for 740 euros each with a stopover in Madrid. — «We booked the flights before we could chicken out, 740 € each with a stopover in Madrid.»
- 🟢 · ✅ e148-2: `opinion` Feels that her Spanish needs urgent practice. — «Now my Spanish has a deadline.»
- 🟢 · ✅ e148-2: `decision` Plans to find a new tandem before Mateo leaves. — «Need to find a new tandem before Mateo leaves.»
