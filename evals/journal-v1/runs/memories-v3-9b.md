# Memory extraction: qwen3.5-9b-q4_k_m/memories-v3

36 entries, 144 proposals, 0 errors, 26.0s per entry (max 51.7s).

| Measure | Result |
| --- | --- |
| Core memories found (recall) | 48/51 (94%) |
| … dev | 5/5 (100%) |
| … test | 43/46 (93%) |
| … fr | 20/21 (95%) |
| … en | 22/24 (92%) |
| … mixed | 6/6 (100%) |
| … long | 9/12 (75%) |
| Core memories found by an accurate statement (hand-graded) | 47/51 (92%) |
| Kept proposals: accurate (hand-graded) | 89/141 (63%) |
| Kept proposals: true but trivial | 26/141 (18%) |
| Kept proposals: wrong | 26/141 (18%) |
| Optional memories found | 23/35 (66%) |
| Dropped: quote not in the entry | 3/144 (2%) |
| Kept proposals grounded in a gold passage | 84/141 (60%) |
| Kind agrees with gold (grounded only) | 53/84 (63%) |
| Misattributed (trap fired) | 5/141 (4%) |
| Wrong language | 28/141 (20%) |
| First person or "the user" | 0/141 (0%) |
| Kept on entries with nothing to remember | 2 |

## Details

Hand grades: 🟢 accurate · ⚪ trivial · 🔴 wrong

✅ grounded in gold · ➕ not in gold (read it: extra or wrong) · 🕳️ missed core memory

### e001 (dev, fr, 391 chars, 21.9s)
- 🟢 · ✅ e001-1 · 🌐 en: `decision` Decides to keep a daily journal for the year. — «J'ai envie de tenir ce journal tous les jours cette année, au moins quelques lignes.»
- 🟢 · ✅ e001-2, e001-3 · 🌐 en: `preference` Plans to improve sleep, resume pottery, run regularly, and stop saying yes to everything at work. — «Objectifs flous : mieux dormir, reprendre la poterie, courir régulièrement, et arrêter de dire oui à tout au boulot.»
- ⚪ · ✅ e001-4 · 🌐 en: `event` Returns from a trip to Brittany. — «depuis qu'on est revenus de Bretagne»
- ⚪ · ✅ e001-4 · 🌐 en: `experience` Experiences the pet Pistache sulking and sleeping on Thomas's sweater. — «Pistache boude depuis qu'on est revenus de Bretagne, elle dort sur le pull de Thomas et refuse de me regarder.»

### e002 (dev, en, 127 chars, 3.3s)

### e003 (dev, fr, 113 chars, 3.4s)

### e005 (dev, fr, 75 chars, 13.4s)
- 🟢 · ✅ e005-1: `experience` Se réveille à 4h10. — «Réveillée à 4h10.»
- ❌ dropped (this memory was not kept: its quote is not in the entry): `experience` Subit ce réveil régulièrement. — «Encore.»
- 🔴 · ➕ unmatched: `preference` Trouve le plafond intéressant à cette heure-là. — «Le plafond est très intéressant à cette heure-là.»

### e010 (dev, fr, 213 chars, 23.2s)
- 🟢 · ✅ e010-1: `event` Raconte des messages de recruteuse à Thomas. — «J'ai raconté le message de la recruteuse à Thomas pendant le dîner»
- 🔴 · ➕ unmatched: `experience` Réagit avec humour aux questions sur un déménagement à Lyon. — «« Lyon ? Et tu ferais quoi, tu mangerais des quenelles tous les soirs ? »»
- 🔴 · ➕ unmatched: `preference` Préfère passer à autre chose après une discussion légère. — «On est passés à autre chose.»
- ⚪ · ➕ unmatched: `preference` Aime manger des pâtes au pesto. — «Pâtes au pesto»
- ⚪ · ➕ unmatched: `decision` Choisit de se coucher tôt. — «série, dodo.»

### e012 (test, mixed, 251 chars, 17.1s)
- 🟢 · ✅ e012-1: `experience` Travaille comme designer depuis huit ans. — «Je suis designer depuis huit ans.»
- ⚪ · ➕ unmatched: `event` Boit une bière tiède au bureau. — «j'ai bu une bière tiède»
- ⚪ · ➕ unmatched: `experience` Écoute les explications de Bastien sur les multiples de 4 pour l'espacement. — «Bastien, le nouveau lead design system, m'a expliqué pendant vingt minutes why every spacing must be a multiple of 4.»

### e016 (test, fr, 278 chars, 21.7s)
- 🟢 · ✅ e016-1 · 🌐 en: `experience` Runs 8 km in 46 minutes. — «Course ce matin aux Buttes-Chaumont : 8 km en 46 minutes»
- 🔴 · ➕ unmatched · 🌐 en: `experience` Has strong knees. — «Les genoux ont tenu.»
- 🟢 · ✅ e016-2 · 🌐 en: `decision` Plans to sign up for a 10 km race in October. — «Je veux m'inscrire à une course de 10 km en octobre, ça me ferait un objectif.»
- 🔴 · ➕ unmatched · ⚠️ misattributed? (other people did tai-chi): `experience` Enjoys tai-chi practitioners. — «Il y avait plein de gens qui faisaient du tai-chi près du temple de la Sibylle.»

### e017 (test, en, 277 chars, 29.6s)
- 🟢 · ✅ e017-1: `event` Calls brother Hugo. — «Called my brother Hugo tonight.»
- 🟢 · ➕ unmatched: `experience` Notices Hugo sounds restless. — «He sounds restless.»
- 🟢 · ➕ unmatched: `story` Knows Hugo has worked at the port authority in Marseille for six years. — «He's been at the port authority in Marseille for six years»
- 🟢 · ➕ unmatched: `idea` Thinks Hugo might quit to open a bike repair shop. — «says he's thinking of quitting to open a bike repair shop.»
- 🔴 · ➕ unmatched: `fact` Has been fixing bikes for friends in his garage forever. — «He's been fixing bikes for friends in his garage forever»
- 🟢 · ➕ unmatched: `opinion` Considers Hugo's plan not crazy. — «so it's not crazy.»

### e018 (test, en, 259 chars, 25.5s)
- 🟢 · ✅ e018-1: `decision` Plans to learn Spanish using Duolingo. — «Started Spanish on Duolingo this morning!»
- 🟢 · ✅ e018-4: `preference` Prefers a ten-minute daily study session. — «Ten minutes a day.»
- 🟢 · ✅ e018-2: `event` Discusses a trip to Mexico with Thomas. — «Thomas and I keep talking about going to Mexico next spring»
- ⚪ · ➕ unmatched: `experience` Finds the little owl on the app motivating. — «The little owl is weirdly motivating.»
- 🟢 · ✅ e018-3: `opinion` Believes the app might be sufficient for learning. — «Honestly I think this app might be all I need.»

### e021 (test, fr, 1718 chars, 51.7s)
- 🟢 · ✅ e021-1: `experience` A vécu une journée difficile marquée par une coupe budgétaire de 20 % et des gel d'embauches. — «Coupe budgétaire de 20 % sur l'ensemble des équipes produit et marketing. Gel des embauches jusqu'à nouvel ordre.»
- 🟢 · ✅ e021-3: `preference` Déteste la position de devoir regarder Noé dans les yeux en sachant que son contrat ne sera pas renouvelé. — «Je vais devoir le regarder dans les yeux tous les jours en sachant ça. Je déteste cette position.»
- 🟢 · ✅ e021-4: `opinion` Estime que le projet Boussole risque de ne pas survivre à la situation financière actuelle car il ne rapporte rien. — «Je me demande si le projet va survivre à tout ça, vu qu'il ne rapporte rien pour l'instant.»
- 🟢 · ➕ unmatched: `experience` A eu du mal à se concentrer sur son travail après-midi suite à l'annonce des coupes budgétaires. — «Impossible de me concentrer.»
- 🔴 · ✅ e021-5: `reasoning` Trouve que Bastien est facile à énerver quand il dit que la coupe est une opportunité alors qu'il vient d'obtenir un CDI. — «Bastien a dit très fort que c'était « une opportunité pour se concentrer sur l'essentiel », ce qui m'a un peu énervée. Facile à dire quand on vient d'arriver avec un CDI tout neuf.»
- 🟢 · ✅ e021-2: `event` A reçu une assurance de la part de Sophie concernant la sécurité de son poste et de l'équipe design. — «En fait elle voulait me rassurer : mon poste n'est pas menacé, l'équipe design n'est pas touchée « pour l'instant ».»

### e023 (test, en, 274 chars, 21.0s)
- ⚪ · ➕ unmatched: `event` Propose a new button variant for the Boussole onboarding. — «proposing it»
- 🟢 · ✅ e023-1: `opinion` Considers Bastien rigid. — «He's so rigid.»
- 🟢 · ➕ unmatched: `reasoning` Believes Bastien follows rules for the sake of rules. — «Rules for the sake of rules.»
- 🟢 · ✅ e023-1: `opinion` Does not expect to enjoy working with Bastien. — «I don't think I'm going to enjoy working with him.»

### e026 (test, mixed, 129 chars, 14.6s)
- ⚪ · ➕ unmatched: `experience` Mange sa salade en silence lors de réunions où l'on parle de réductions. — «J'ai mangé ma salade en silence.»
- ⚪ · ➕ unmatched: `experience` Écoute les rumeurs sur les coupures sans savoir ce qui est vrai. — «Rumeurs partout, nobody knows anything.»

### e040 (test, en, 137 chars, 12.9s)
- 🟢 · ➕ unmatched: `preference` Prefers afternoon matcha latte to coffee. — «At least it's not coffee.»
- 🟢 · ✅ e040-1: `experience` Enjoys a ten-minute break at Kissa café. — «My favourite ten minutes of the day.»

### e041 (test, fr, 304 chars, 28.9s)
- 🟢 · ✅ e041-1: `experience` Se réveille entre 4h et 4h30 et ne peut plus s'endormir. — «Je me réveille toujours entre 4h et 4h30, et impossible de me rendormir.»
- 🟢 · ✅ e041-3: `decision` Place le téléphone dans la cuisine une heure avant de dormir. — «On a mis le téléphone dans la cuisine ce soir.»
- 🟢 · ✅ e041-2: `reasoning` Attribue les troubles du sommeil au stress du travail. — «Je pense que c'est le stress du boulot.»
- 🟢 · ➕ unmatched: `preference` Suit des conseils d'hygiène du sommeil comme la température de la chambre. — «J'ai lu des trucs sur l'hygiène du sommeil : pas d'écran une heure avant, chambre à 18°, pas d'alcool.»

### e044 (test, en, 267 chars, 34.5s)
- 🟢 · ✅ e044-1 · 🌐 fr: `preference` Considère l'application Duolingo comme un jeu plutôt qu'un véritable enseignant. — «I'm starting to think this app is a game, not a teacher.»
- 🟢 · ✅ e044-2 · 🌐 fr: `experience` A maintenu une série de 12 jours sur Duolingo. — «Duolingo streak: 12 days.»
- 🟢 · ✅ e044-2 · 🌐 fr: `experience` Est incapable de former des phrases en espagnol. — «Spanish I can actually speak: zero sentences.»
- ⚪ · ➕ unmatched · 🌐 fr: `event` A tenté de raconter à Thomas ce qu'il avait fait en espagnol. — «I tried to tell Thomas what I did today in Spanish»
- ⚪ · ➕ unmatched · 🌐 fr: `experience` N'a réussi à dire qu'une seule phrase en espagnol. — «and only managed 'yo como una manzana'.»
- 🟢 · ✅ e044-1 · 🌐 fr: `reasoning` Croit que l'application récompense la présence plutôt que l'apprentissage. — «It rewards me for showing up, not for learning.»

### e054 (test, en, 404 chars, 22.9s)
- 🔴 · ➕ unmatched: `experience` Discusses the high personal cost of moving for a teaching career. — «He explained that for a teacher, moving isn't just quitting: he'd have to ask for a 'mutation' to the Lyon académie, and with his points it could take years.»
- 🔴 · ✅ e054-1: `opinion` Feels resentment toward the financial and professional sacrifices required for relocation. — «He said 'I'm not saying no, I'm saying it costs me more than it costs you.' That's true and I hate it.»
- 🟢 · ✅ e054-1: `event` Had a long conversation with Thomas about Lyon. — «Long talk with Thomas about Lyon tonight, the real one.»

### e062 (test, fr, 449 chars, 38.7s)
- 🔴 · ✅ e062-2: `experience` Prefers walking over running during hikes. — «On a marché, pas couru (Thomas dit que la course c'est « mon truc à moi »).»
- 🟢 · ✅ e062-1 · 🌐 en: `event` Hiked 14 km around the gorges d'Apremont in the Fontainebleau forest. — «Grande randonnée en forêt de Fontainebleau avec Thomas : 14 km autour des gorges d'Apremont.»
- 🟢 · ✅ e062-3 · 🌐 en: `decision` Chose to avoid talking about Lyon during the outing. — «On n'a pas parlé de Lyon une seule fois.»
- 🔴 · ✅ e062-3 · 🌐 en: `value` Values intentional silence and presence in nature. — «C'était volontaire et c'était bien.»
- ⚪ · ➕ unmatched · 🌐 en: `experience` Enjoys the smell of mushrooms and wet leaves. — «Des rochers partout, des grimpeurs avec leurs crash pads, une odeur de champignons et de feuilles mouillées.»
- ⚪ · ➕ unmatched · 🌐 en: `preference` Picks a flat rock for picnics. — «On a pique-niqué sur un gros rocher plat : sandwichs comté-cornichons, pommes, thermos de thé.»

### e069 (test, mixed, 384 chars, 37.4s)
- 🟢 · ✅ e069-1: `event` A un premier tandem d'espagnol avec Mateo. — «Premier tandem d'espagnol tonight with Mateo, un mec de Valence qui veut améliorer son français.»
- 🟢 · ✅ e069-2: `preference` Préfère les échanges linguistiques en direct aux applications. — «This is SO much better than the app.»
- 🟢 · ✅ e069-2: `experience` A parlé plus en une heure qu'en trois semaines de Duolingo. — «J'ai plus parlé en une heure qu'en trois semaines de Duolingo.»
- 🟢 · ✅ e069-1: `decision` Compte recommencer la semaine prochaine. — «On recommence la semaine prochaine.»
- 🟢 · ➕ unmatched: `experience` A corrigé gentiment la phrase « je suis excité » de Mateo. — «He corrected me gently, I corrected his « je suis excité » (lol).»
- 🔴 · ➕ unmatched: `value` Vaut l'effort de se retrouver dans un café à Oberkampf pour pratiquer. — «On s'est retrouvés dans un café à Oberkampf : 45 min en espagnol, 45 min en français.»

### e071 (test, en, 186 chars, 18.2s)
- 🔴 · ✅ e071-1: `preference` Admire colleagues who love their work. — «I love when he loves his job.»
- ⚪ · ➕ unmatched: `event` Eats mushroom risotto prepared by Thomas. — «Thomas made a mushroom risotto»
- 🔴 · ➕ unmatched: `experience` Listens to colleagues talk about their classes for an hour. — «talked about his terminale class for an hour»

### e075 (test, fr, 553 chars, 40.4s)
- 🟢 · ✅ e075-4 · 🌐 en: `preference` Prefers a salary increase of 10k, a lead position with a team, and lower rents. — «POUR : +10k de salaire ; un vrai poste de lead avec une équipe ; une boîte qui investit au lieu de couper ; des loyers plus bas»
- 🔴 · ➕ unmatched · 🌐 en: `experience` Values the Croix-Rousse neighborhood and plans to move to Marseille. — «Marseille et Hugo à 1h40 de train ; la Croix-Rousse.»
- 🔴 · ➕ unmatched: `decision` Decides to leave Léa behind. — «Léa part de toute façon»
- 🟢 · ➕ unmatched · 🌐 en: `fact` Is concerned about Thomas's potential mutation which could take years. — «CONTRE : Thomas et sa mutation qui peut prendre des années»
- 🟢 · ✅ e075-5 · 🌐 en: `value` Values their running training routine. — «mon parcours de course»
- 🟢 · ✅ e075-1, e075-2 · 🌐 en: `reasoning` Fears starting over socially at 34 and considers moving to escape work rather than pursue something new. — «recommencer de zéro socialement à 34 ans ; partir peut-être pour fuir le boulot plutôt que pour aller vers quelque chose.»

### e080 (test, fr, 137 chars, 19.1s)
- 🔴 · ➕ unmatched · ⚠️ misattributed? (Thomas came home exhausted from his school): `event` Retourne épuisé du lycée de Montreuil après une réunion parents-profs qui a dégénéré. — «Thomas rentre épuisé du lycée de Montreuil, une réunion parents-profs qui a dégénéré.»
- ⚪ · ➕ unmatched: `experience` Mange des œufs au plat devant une série nulle. — «On a mangé des œufs au plat devant une série nulle.»

### e090 (test, en, 366 chars, 26.8s)
- 🟢 · ✅ e090-2: `event` Discusses moving to Lyon with Thomas. — «Heavy talk with Thomas tonight. He said that if I really want Lyon, he'll follow, take a year of unpaid leave if needed, and figure it out.»
- 🟢 · ✅ e090-1: `preference` Does not want Thomas to sacrifice anything. — «I said I didn't want him to sacrifice anything.»
- ⚪ · ➕ unmatched: `experience` Went to bed without deciding anything. — «We went to bed without deciding anything.»
- 🔴 · ✅ e090-3: `opinion` Thinks Thomas's willingness to sacrifice is sad. — «He said 'that's what couples do sometimes'. We went to bed without deciding anything. I keep thinking about the face he made.»

### e096 (test, fr, 55 chars, 5.4s)

### e101 (test, fr, 399 chars, 28.3s)
- 🟢 · ✅ e101-2: `event` Celebrate Thomas's 36th birthday. — «Anniversaire de Thomas, 36 ans !»
- 🟢 · ✅ e101-1 · 🌐 en: `preference` Makes blue mugs in the workshop. — «Je lui ai offert les deux mugs bleus de l'atelier.»
- ⚪ · ➕ unmatched: `experience` Dines at a Georgian restaurant on the rue de la Fontaine-au-Roi. — «Dîner au restaurant géorgien de la rue de la Fontaine-au-Roi : khatchapouri, khinkalis, un vin orange très bizarre.»
- 🔴 · ➕ unmatched · 🌐 en: `opinion` Believes the year was beautiful regardless of the decision made. — «Il m'a dit « quelle que soit ta décision, cette année était belle ».»

### e104 (test, fr, 1605 chars, 49.5s)
- 🟢 · ✅ e104-1: `decision` Refuse l'offre d'Orsa. — «Donc voilà ce que j'ai décidé : je refuse l'offre d'Orsa.»
- ❌ dropped (this memory was not kept: its quote is not in the entry): `decision` Demande un rendez-vous à Sophie pour négocier un temps partiel à 80 %. — «Et lundi, je demande un rendez-vous à Sophie pour lui proposer de passer à 80 %, avec mes vendredis libres.»
- 🟢 · ➕ unmatched: `preference` Veut du temps pour la poterie, l'espagnol et des projets personnels. — «pour avoir du temps pour la poterie, l'espagnol et peut-être des projets perso.»
- 🟢 · ✅ e104-4: `reasoning` Considère que rester ne doit pas être une résignation mais un choix. — «Si je reste, je veux que ce soit un choix et pas une résignation.»
- 🟢 · ✅ e104-3: `experience` Se sent poussée vers Lyon par la stagnation et le gel du salaire actuels. — «Ce qui me pousse vers Lyon, honnêtement, c'est surtout ce qui ne va pas ici : les coupes, Boussole en pause, le salaire gelé, la sensation de stagner.»
- 🟢 · ✅ e104-1: `event` Envoie un mail de remerciement à Julien après avoir refusé l'offre. — «J'ai écrit le mail à Julien et je l'ai envoyé à 10h58, avant de pouvoir changer d'avis.»
- 🕳️ missed e104-2: Va proposer à Sophie de passer à 80 % avec les vendredis libres.

### e113 (test, en, 1774 chars, 48.9s)
- 🟢 · ✅ e113-2: `decision` Stopped drinking caffeine after 2pm. — «So I stopped. No caffeine after 2pm, starting last Thursday.»
- 🟢 · ✅ e113-1: `experience` Discovered that late matcha lattes cause waking up between 3:50 and 4:30. — «Every day I bought a matcha latte after 3pm, I woke up between 3:50 and 4:30.»
- 🟢 · ➕ unmatched: `reasoning` Realized the 'weekends are better' sleep pattern was actually just the absence of matcha. — «The 'weekends are better' thing I'd been blaming on work stress was actually just... no matcha.»
- ⚪ · ✅ e113-4: `preference` Prefers to verify personal habits by cross-checking sleep tracker data with bank statements. — «I went back through the sleep tracker data for the last six weeks and cross-checked with my calendar and my bank statements»
- ⚪ · ➕ unmatched: `event` Texted Léa a screenshot of the graph showing the correlation between matcha and insomnia. — «I texted Léa a screenshot of the graph and she replied 'je t'envoie ma facture'.»
- 🟢 · ✅ e113-3: `experience` Slept straight through until 6:10, 6:40 and 6:25 for three nights in a row after stopping the habit. — «But the last three nights I slept straight through until 6:10, 6:40 and 6:25.»

### e114 (test, mixed, 145 chars, 18.2s)
- 🟢 · ✅ e114-1: `preference` Refuse afternoon coffee to avoid caffeine. — «I said no thanks, plus de caféine l'après-midi.»
- ⚪ · ➕ unmatched: `experience` Has team lunches cancelled as usual. — «Team lunch annulé, as usual.»
- 🔴 · ➕ unmatched: `event` Accepts coffee offered by Bastien despite saying no. — «Bastien m'a apporté un café sans que je demande.»

### e115 (test, fr, 97 chars, 19.6s)
- 🟢 · ✅ e115-1: `preference` Choisit de remplacer le matcha de 16h par une tisane verveine. — «Remplacé le matcha de 16h par une tisane verveine.»
- ⚪ · ➕ unmatched: `experience` Se fait moquer par les collègues. — «Les collègues se moquent de moi.»
- ⚪ · ✅ e115-2: `experience` Dort. — «Je dors, moi.»

### e125 (test, mixed, 275 chars, 28.9s)
- 🟢 · ✅ e125-1: `experience` Dort d'une traite après des journées ensoleillées. — «Four days of sun, et j'ai dormi d'une traite every single night.»
- 🟢 · ✅ e125-1: `preference` Évite le matcha et les réveils à 4h du matin. — «No matcha, no 4am.»
- 🟢 · ✅ e125-2: `idea` Imagine un logo composé d'une roue et d'une vague. — «Hugo's logo already in my head : une roue, une vague.»
- 🔴 · ➕ unmatched · ⚠️ misattributed? (the cat ate an olive): `event` Reçoit un message d'une collègue expliquant qu'un animal a mangé une olive. — «Mme Benali a laissé un mot : « elle a mangé une olive, désolée ».»

### e130 (test, en, 354 chars, 34.0s)
- 🟢 · ✅ e130-1: `preference` Prefers real conversation over language apps. — «real conversation beats the app by miles.»
- 🟢 · ✅ e130-1: `decision` Cancelled a Duolingo Super subscription. — «Came home and cancelled my Duolingo Super subscription.»
- 🟢 · ➕ unmatched: `event` Had a fourth tandem session with Mateo. — «Fourth tandem with Mateo.»
- 🟢 · ✅ e130-3: `experience` Spoke entirely in Spanish with Mateo for 30 minutes. — «We talked for 30 minutes about our families, entirely in Spanish, and I only checked my phone once.»
- 🟢 · ➕ unmatched: `event` Learns that Mateo is moving back to Valencia for good in mid-December. — «Bad news: Mateo goes back to Valencia for good in mid-December.»
- 🟢 · ✅ e130-2: `decision` Plans to find another tandem partner. — «Need to find another tandem partner.»

### e132 (test, fr, 150 chars, 19.9s)
- 🟢 · ✅ e132-1 · 🌐 en: `event` Draws wheels and waves next to Thomas while he corrects copies. — «J'ai dessiné des roues et des vagues à côté de lui.»
- 🔴 · ➕ unmatched · 🌐 en: `experience` Sits on the user's drawings and Thomas's work together. — «Pistache s'est assise sur nos deux travaux.»
- ⚪ · ➕ unmatched · 🌐 en: `opinion` Considers the cat very fair. — «Chat très équitable.»

### e133 (test, en, 1669 chars, 45.5s)
- 🟢 · ➕ unmatched: `event` Negotiated a reduced workload of 80% and Fridays off starting January 4th. — «I asked: 80%, four days a week, Fridays off, from January. Lower salary, of course, prorated.»
- 🟢 · ➕ unmatched: `experience` Felt intense nervousness before a one-on-one meeting with Sophie. — «I was so nervous I'd rewritten the sentence nine times.»
- ❌ dropped (this memory was not kept: its quote is not in the entry): `value` Believes that having room to breathe is more important than working harder. — «I explained it's not about working less hard but about having room to breathe.»
- 🔴 · ➕ unmatched: `event` Advocated for a junior colleague named Noé to keep his contract extended until June. — «when she escalated my request, she also used the moment to fight for Noé, arguing that the design team couldn't lose its junior while a senior was going part-time.»
- 🟢 · ✅ e133-3: `experience` Felt a deep emotional release upon learning that Noé's contract was secured. — «I almost cried in the corridor. That secret had been sitting on my chest since September.»
- 🟢 · ✅ e133-4: `decision` Decided to be honest with Sophie about the Orsa offer despite not planning to mention it. — «I hadn't planned to, but it felt dishonest not to.»
- 🕳️ missed e133-1: Got a 80% schedule approved from January 4th, with Fridays off.
- 🕳️ missed e133-2: Keeps leading the design critique sessions.

### e137 (test, en, 301 chars, 30.8s)
- 🟢 · ✅ e137-3: `experience` Runs 10 km in the rain along the canal. — «Ran 10 km in the rain this morning along the canal.»
- 🟢 · ✅ e137-1: `experience` Experiences sharp pain on the outside of the left knee during runs. — «then a sharp pain on the outside of my left knee.»
- 🟢 · ✅ e137-2: `decision` Decides to stop running for at least a week. — «Decided: no running for at least a week.»
- 🟢 · ➕ unmatched: `preference` Prefers walking over running when injured. — «Walking only.»
- 🟢 · ✅ e137-1: `reasoning` Believes the injury is likely the IT band. — «Probably the IT band, Léa says»
- ⚪ · ➕ unmatched: `value` Values advice from Léa. — «Léa says (by text, on a Sunday morning, she's a saint).»

### e143 (test, en, 548 chars, 36.2s)
- 🟢 · ✅ e143-1: `decision` Revises past judgments about colleagues. — «I was wrong about Bastien.»
- 🟢 · ✅ e143-1: `experience` Paired with Bastien for three hours on onboarding components. — «Today we paired for three hours on the onboarding components and it was the best working session I've had all year.»
- 🟢 · ✅ e143-2: `opinion` Believes that rigid behavior on the surface does not mean being closed. — «Lesson: rigid on the surface isn't the same as closed.»
- 🟢 · ✅ e143-4: `value` Appreciates rules that allow moving fast without breaking things. — «His 'rules' are actually there so people like me can move fast without breaking things»
- 🔴 · ➕ unmatched · ⚠️ misattributed? (Bastien defended the user's work): `event` Defended their work in October when nobody else did. — «He also defended my work in October when nobody else did.»
- 🔴 · ✅ e143-3: `preference` Values colleagues who add personal touches to shared libraries. — «he added my 6px radius to the library as a token, with my name in the description.»

### e145 (test, fr, 146 chars, 20.1s)
- 🔴 · ✅ e145-1, e145-2: `preference` Fait la grasse matinée le jour de la Toussaint. — «Grasse mat jusqu'à 8h (!!). Thomas corrige ses copies, moi je finis le logo de Hugo.»
- 🟢 · ✅ e145-1: `experience` Termine le logo de Hugo. — «Thomas corrige ses copies, moi je finis le logo de Hugo.»
- ⚪ · ➕ unmatched · ⚠️ misattributed? (Thomas is the one grading papers): `story` Laisse Pistache dormir sur les copies. — «Pistache dort sur les copies, évidemment.»

### e148 (test, en, 318 chars, 25.0s)
- 🟢 · ✅ e148-1: `decision` Plans a two-week trip to Mexico in April. — «Decision made with Thomas tonight: Mexico is happening.»
- 🟢 · ✅ e148-1: `event` Books flights to Mexico City and Oaxaca with a stopover in Madrid. — «We booked the flights before we could chicken out, 740 € each with a stopover in Madrid.»
- 🟢 · ✅ e148-2: `preference` Feels a sense of urgency to improve Spanish skills. — «Now my Spanish has a deadline.»
- 🟢 · ✅ e148-2: `decision` Decides to find a new tandem instructor before Mateo leaves. — «Need to find a new tandem before Mateo leaves.»
