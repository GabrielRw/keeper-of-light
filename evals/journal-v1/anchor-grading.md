# Anchor grading (60 proposed memories)

Grade each numbered statement against its entry, as if you were approving memories about the diarist:

- **o** — accurate and worth keeping (you would approve it, maybe after a small edit)
- **t** — true but trivial (you would not bother keeping it)
- **w** — wrong: false, distorted, or about someone else

Write one line per item in a file such as `anchor-owner.tsv`: the number, a tab or space, then the letter (for example `12 w`). Then run:

    python3 evals/journal-v1/grade_pool.py anchor list > /dev/null   # refreshes the numbering
    python3 evals/journal-v1/grade_pool.py agree anchor anchor-owner.tsv


## e001
Première entrée dans ce nouveau carnet (enfin, cette app). Rentrée officielle. Pistache boude depuis qu'on est revenus de Bretagne, elle dort sur le pull de Thomas et refuse de me regarder. J'ai envie de tenir ce journal tous les jours cette année, au moins quelques lignes. Objectifs flous : mieux dormir, reprendre la poterie, courir régulièrement, et arrêter de dire oui à tout au boulot.

1. Plans to improve sleep, resume pottery, run regularly, and stop saying yes to everything at work. «Objectifs flous : mieux dormir, reprendre la poterie, courir régulièrement, et arrêter de dire oui à tout au boulot.»

## e003
Café, tartines, pluie. Pistache a encore fait tomber le basilic de l'étagère en me regardant droit dans les yeux.

2. Regarde le basilic tomber de l'étagère. «Pistache a encore fait tomber le basilic de l'étagère en me regardant droit dans les yeux.»

## e010
J'ai raconté le message de la recruteuse à Thomas pendant le dîner, il a rigolé : « Lyon ? Et tu ferais quoi, tu mangerais des quenelles tous les soirs ? » On est passés à autre chose. Pâtes au pesto, série, dodo.

3. Réagit avec humour aux questions sur un déménagement à Lyon. «« Lyon ? Et tu ferais quoi, tu mangerais des quenelles tous les soirs ? »»
4. Change de sujet rapidement après les discussions sur l'emploi. «On est passés à autre chose.»

## e012
Friday drinks au bureau. Bastien, le nouveau lead design system, m'a expliqué pendant vingt minutes why every spacing must be a multiple of 4. Genre, je sais, Bastien. Je suis designer depuis huit ans. Bref, j'ai bu une bière tiède et je suis rentrée.

5. A bu une bière tiède avant de rentrer. «Bref, j'ai bu une bière tiède et je suis rentrée.»
6. A travaillé huit ans dans le design. «Je suis designer depuis huit ans.»
7. A bu une bière tiède et est rentrée. «j'ai bu une bière tiède et je suis rentrée.»
8. A bu une bière tiède le vendredi. «j'ai bu une bière tiède»
9. Est designer depuis huit ans. «Je suis designer depuis huit ans.»
10. Préfère que les espacements soient des multiples de 4. «Bastien, le nouveau lead design system, m'a expliqué pendant vingt minutes why every spacing must be a multiple of 4.»
11. A terminé la réunion et est rentrée. «et je suis rentrée.»
12. Se sent compétente dans son métier. «Genre, je sais, Bastien.»
13. A assisté à une séance de dégustation de bière au bureau. «Friday drinks au bureau.»

## e016
Course ce matin aux Buttes-Chaumont : 8 km en 46 minutes, trois tours du parc plus l'aller-retour. Les genoux ont tenu. Il y avait plein de gens qui faisaient du tai-chi près du temple de la Sibylle. Je veux m'inscrire à une course de 10 km en octobre, ça me ferait un objectif.

14. A couru 8 km sans que ses genoux ne lâchent. «Les genoux ont tenu.»

## e018
Started Spanish on Duolingo this morning! Thomas and I keep talking about going to Mexico next spring, so I want to be able to do more than point at menus. Ten minutes a day. The little owl is weirdly motivating. Honestly I think this app might be all I need.

15. Wants to be able to speak Spanish beyond pointing at menus. «Thomas and I keep talking about going to Mexico next spring, so I want to be able to do more than point at menus.»

## e021
Grosse journée. All-hands à 10h, toute la boîte dans la grande salle, même les gens de Nantes en visio. Le CEO a commencé par les bonnes nouvelles — le nombre d'utilisateurs actifs qui monte, le nouveau partenariat avec la banque — et là tout le monde a compris que les mauvaises allaient suivre. Ça n'a pas raté.

Coupe budgétaire de 20 % sur l'ensemble des équipes produit et marketing. Gel des embauches jusqu'à nouvel ordre. Tous les contrats freelance arrêtés à la fin du mois, ce qui veut dire qu'on perd Antoine, l'illustrateur, et la rédactrice UX qui bossait avec nous depuis deux ans. Plus de budget formation, plus de déjeuners d'équipe le mercredi, plus de conférences. Il a utilisé le mot « sobriété » au moins six fois. J'ai compté.

L'ambiance après était bizarre. Les gens chuchotaient devant la machine à café. Bastien a dit très fort que c'était « une opportunité pour se concentrer sur l'essentiel », ce qui m'a un peu énervée. Facile à dire quand on vient d'arriver avec un CDI tout neuf.

J'ai passé l'après-midi à faire semblant de travailler sur les écrans de Boussole. Impossible de me concentrer. Je me demande si le projet va survivre à tout ça, vu qu'il ne rapporte rien pour l'instant.

À 17h, Sophie m'a demandé de passer dans la petite salle. J'ai cru que c'était pour moi, j'avais le cœur qui tapait. En fait elle voulait me rassurer : mon poste n'est pas menacé, l'équipe design n'est pas touchée « pour l'instant ». Mais elle m'a dit, en me demandant de garder ça pour moi, que le contrat de Noé, notre designer junior en CDD, ne sera pas renouvelé en décembre. Il ne le sait pas encore. Je vais devoir le regarder dans les yeux tous les jours en sachant ça. Je déteste cette position.

16. Doute de la viabilité d'un projet qui ne rapporte rien actuellement. «Je me demande si le projet va survivre à tout ça, vu qu'il ne rapporte rien pour l'instant.»
17. A appris que les recrutements sont suspendus. «Gel des embauches jusqu'à nouvel ordre.»
18. Est impressionnée par l'ampleur de la réunion. «Grosse journée.»
19. A perdu Antoine l'illustrateur et la rédactrice UX qui travaillait avec elle depuis deux ans. «Tous les contrats freelance arrêtés à la fin du mois, ce qui veut dire qu'on perd Antoine, l'illustrateur, et la rédactrice UX qui bossait avec nous depuis deux ans.»

## e023
Design system review this morning. Bastien rejected my new button variant for the Boussole onboarding because it 'doesn't exist in the library'. Yes, that's why I'm proposing it?? He's so rigid. Rules for the sake of rules. I don't think I'm going to enjoy working with him.

20. Values flexibility in design proposals over strict adherence to existing libraries. «Yes, that's why I'm proposing it??»

## e026
Lunch avec l'équipe : everyone's talking about the cuts. Rumeurs partout, nobody knows anything. J'ai mangé ma salade en silence.

21. Dîne avec l'équipe. «Lunch avec l'équipe»
22. A dîné avec l'équipe. «Lunch avec l'équipe : everyone's talking about the cuts.»
23. Mange sa salade en silence. «J'ai mangé ma salade en silence.»

## e040
Afternoon matcha latte at Kissa, the tiny café downstairs from the office. My favourite ten minutes of the day. At least it's not coffee.

24. Prefers her afternoon break to involve a matcha latte rather than coffee. «At least it's not coffee.»

## e041
Les nuits sont de pire en pire. Je me réveille toujours entre 4h et 4h30, et impossible de me rendormir. J'ai lu des trucs sur l'hygiène du sommeil : pas d'écran une heure avant, chambre à 18°, pas d'alcool. On a mis le téléphone dans la cuisine ce soir. On verra. Je pense que c'est le stress du boulot.

25. A placé le téléphone dans la cuisine ce soir. «On a mis le téléphone dans la cuisine ce soir.»

## e044
Duolingo streak: 12 days. Spanish I can actually speak: zero sentences. I tried to tell Thomas what I did today in Spanish and only managed 'yo como una manzana'. I'm starting to think this app is a game, not a teacher. It rewards me for showing up, not for learning.

26. Feels the app rewards showing up rather than learning. «It rewards me for showing up, not for learning.»

## e054
Long talk with Thomas about Lyon tonight, the real one. He was calmer than last week. He explained that for a teacher, moving isn't just quitting: he'd have to ask for a 'mutation' to the Lyon académie, and with his points it could take years. Or he'd have to take unpaid leave and do supply teaching. He said 'I'm not saying no, I'm saying it costs me more than it costs you.' That's true and I hate it.

27. Hates that Thomas's situation is more costly than hers. «That's true and I hate it.»
28. Understands that a teacher needs a mutation to move academies. «he'd have to ask for a 'mutation' to the Lyon académie»
29. Prefers stability over the option of unpaid leave and supply teaching. «Or he'd have to take unpaid leave and do supply teaching.»
30. Believes moving for a teacher involves significant bureaucratic hurdles. «He explained that for a teacher, moving isn't just quitting: he'd have to ask for a 'mutation' to the Lyon académie, and with his points it could take years.»
31. Observed that Thomas was calmer than the previous week. «He was calmer than last week.»
32. Values fairness in professional decisions. «That's true and I hate it.»
33. Knows that moving could take years depending on points. «and with his points it could take years.»
34. Understands that Thomas's situation costs him more than it costs the user. «He said 'I'm not saying no, I'm saying it costs me more than it costs you.'»
35. Understands that a teacher needs a mutation to move to the Lyon académie. «He explained that for a teacher, moving isn't just quitting: he'd have to ask for a 'mutation' to the Lyon académie»

## e062
Grande randonnée en forêt de Fontainebleau avec Thomas : 14 km autour des gorges d'Apremont. On a marché, pas couru (Thomas dit que la course c'est « mon truc à moi »). Des rochers partout, des grimpeurs avec leurs crash pads, une odeur de champignons et de feuilles mouillées. On a pique-niqué sur un gros rocher plat : sandwichs comté-cornichons, pommes, thermos de thé. On n'a pas parlé de Lyon une seule fois. C'était volontaire et c'était bien.

36. A fait une randonnée de 14 km avec Thomas. «Grande randonnée en forêt de Fontainebleau avec Thomas : 14 km autour des gorges d'Apremont.»
37. A marché à la place de courir. «On a marché, pas couru (Thomas dit que la course c'est « mon truc à moi »).»
38. Aime les pique-niques simples avec des sandwichs, des pommes et du thé. «sandwichs comté-cornichons, pommes, thermos de thé»
39. Marche en forêt de Fontainebleau avec Thomas. «Grande randonnée en forêt de Fontainebleau avec Thomas : 14 km autour des gorges d'Apremont.»

## e069
Premier tandem d'espagnol tonight with Mateo, un mec de Valence qui veut améliorer son français. On s'est retrouvés dans un café à Oberkampf : 45 min en espagnol, 45 min en français. J'ai plus parlé en une heure qu'en trois semaines de Duolingo. He corrected me gently, I corrected his « je suis excité » (lol). This is SO much better than the app. On recommence la semaine prochaine.

40. Compte recommencer la semaine prochaine. «On recommence la semaine prochaine.»

## e071
Thomas made a mushroom risotto and talked about his terminale class for an hour. One of his students wrote an essay about the Commune that made him tear up. I love when he loves his job.

41. Vive Thomas d'une émotion provoquée par un devoir d'élève. «One of his students wrote an essay about the Commune that made him tear up.»
42. Observed Thomas making mushroom risotto. «Thomas made a mushroom risotto»

## e075
Liste Lyon, version propre.

POUR : +10k de salaire ; un vrai poste de lead avec une équipe ; une boîte qui investit au lieu de couper ; des loyers plus bas (en théorie) ; Léa part de toute façon ; Marseille et Hugo à 1h40 de train ; la Croix-Rousse.

CONTRE : Thomas et sa mutation qui peut prendre des années ; Inès ; l'atelier de poterie et Mireille ; mon parcours de course ; recommencer de zéro socialement à 34 ans ; partir peut-être pour fuir le boulot plutôt que pour aller vers quelque chose.

Le dernier point est celui qui me dérange le plus.

43. Désire l'atelier de poterie et Mireille. «l'atelier de poterie et Mireille»
44. Peut envisager de partir pour fuir le travail plutôt que pour avancer. «partir peut-être pour fuir le boulot plutôt que pour aller vers quelque chose»
45. Choisit la Croix-Rousse comme lieu de résidence. «la Croix-Rousse.»

## e080
Thomas rentre épuisé du lycée de Montreuil, une réunion parents-profs qui a dégénéré. On a mangé des œufs au plat devant une série nulle.

46. Retourne épuisé du lycée de Montreuil après une réunion parents-profs qui a dégénéré. «Thomas rentre épuisé du lycée de Montreuil, une réunion parents-profs qui a dégénéré.»

## e101
Anniversaire de Thomas, 36 ans ! Je lui ai offert les deux mugs bleus de l'atelier. Il a reconnu tout de suite que c'était moi qui les avais faits et il a bu son café dans les deux en même temps pour me faire rire. Dîner au restaurant géorgien de la rue de la Fontaine-au-Roi : khatchapouri, khinkalis, un vin orange très bizarre. Il m'a dit « quelle que soit ta décision, cette année était belle ».

47. Dines at a Georgian restaurant on the rue de la Fontaine-au-Roi. «Dîner au restaurant géorgien de la rue de la Fontaine-au-Roi : khatchapouri, khinkalis, un vin orange très bizarre.»

## e104
Je me suis réveillée à 6h (pas à 4h, déjà ça) et j'ai su. Pas de grande révélation, juste une évidence calme, comme quand on sait qu'on a assez mangé.

J'ai passé la matinée à vérifier que ce n'était pas juste la fatigue. J'ai relu ma liste pour/contre. J'ai relu la lettre de mamie. J'ai repensé à ce qu'a dit Inès, à ce qu'a dit Hugo, au visage de Thomas la semaine dernière, à la réponse de Julien hier sur le télétravail.

Ce qui me pousse vers Lyon, honnêtement, c'est surtout ce qui ne va pas ici : les coupes, Boussole en pause, le salaire gelé, la sensation de stagner. Ce n'est pas Orsa en elle-même, ni Lyon. Si je pars, je pars pour fuir. Mamie avait raison, j'emporterais tout ça dans la valise. Et je demanderais à Thomas de tout lâcher pour une fuite. Non.

Mais ne pas partir ne veut pas dire ne rien changer. L'offre d'Orsa m'a montré ce que je vaux sur le marché, et que je peux poser des conditions. Si je reste, je veux que ce soit un choix et pas une résignation.

Donc voilà ce que j'ai décidé : je refuse l'offre d'Orsa. Et lundi, je demande un rendez-vous à Sophie pour lui proposer de passer à 80 %, avec mes vendredis libres, pour avoir du temps pour la poterie, l'espagnol et peut-être des projets perso. Si l'entreprise ne peut pas payer plus, elle peut me donner du temps.

J'ai écrit le mail à Julien et je l'ai envoyé à 10h58, avant de pouvoir changer d'avis. Je l'ai remercié sincèrement, j'ai dit que l'équipe était géniale et que ce n'était pas une question d'Orsa. Il m'a répondu vingt minutes plus tard : « Dommage pour nous, mais je comprends. La porte reste ouverte. »

48. Trouve que le gel du salaire et la stagnation sont les raisons principales de son envie de partir. «Ce qui me pousse vers Lyon, honnêtement, c'est surtout ce qui ne va pas ici : les coupes, Boussole en pause, le salaire gelé, la sensation de stagner.»

## e113
I think I found it. The 4am thing. I'm almost annoyed at how simple it is.

After Léa's comment last week, I did what any designer would do: I made a spreadsheet. I went back through the sleep tracker data for the last six weeks and cross-checked with my calendar and my bank statements (yes, my bank statements, because every matcha latte from Kissa, the café downstairs from the office, shows up as a 5.20 € card payment, which is also its own horror story).

The pattern is ridiculous once you see it. Every day I bought a matcha latte after 3pm, I woke up between 3:50 and 4:30. Every weekend, when I'm not at the office and don't go to Kissa, I slept until 6 or 7. The two Fridays I worked from home: slept fine. The day of the Lyon trip, no Kissa: slept fine, even with all the stress. The 'weekends are better' thing I'd been blaming on work stress was actually just... no matcha.

Then I asked the barista at Kissa how they make it. She was proud to explain: they use a double dose of ceremonial-grade matcha, about four grams per drink. I looked it up and that's roughly 120 mg of caffeine, more than my morning espresso. I'd been drinking a strong coffee at 4pm every day for months while telling everyone I only had one coffee a day. I had literally told Léa I was 'sage'.

So I stopped. No caffeine after 2pm, starting last Thursday. The first two days I had a headache and was grumpy in the onboarding workshop. But the last three nights I slept straight through until 6:10, 6:40 and 6:25. Three nights in a row. I don't think that has happened since July.

The cause of my insomnia wasn't Lyon, it wasn't the budget cuts, it wasn't my soul. It was a green drink with foam on top. I texted Léa a screenshot of the graph and she replied 'je t'envoie ma facture'.

49. Texted Léa a screenshot of the graph showing the correlation between matcha and insomnia. «I texted Léa a screenshot of the graph and she replied 'je t'envoie ma facture'.»
50. Told Léa she was being sage about her caffeine habits. «I had literally told Léa I was 'sage'.»

## e115
Remplacé le matcha de 16h par une tisane verveine. Les collègues se moquent de moi. Je dors, moi.

51. Se repose en dormant. «Je dors, moi.»

## e125
Train back from Marseille. Four days of sun, et j'ai dormi d'une traite every single night. No matcha, no 4am. Hugo's logo already in my head : une roue, une vague. Pistache was waiting by the door, screaming. Mme Benali a laissé un mot : « elle a mangé une olive, désolée ».

52. Reçoit un mot de Mme Benali expliquant qu'elle a mangé une olive. «Mme Benali a laissé un mot : « elle a mangé une olive, désolée ».»
53. Préfère le matcha. «No matcha, no 4am.»

## e130
Fourth tandem with Mateo. We talked for 30 minutes about our families, entirely in Spanish, and I only checked my phone once. Came home and cancelled my Duolingo Super subscription. I'm a bit sad for the owl but real conversation beats the app by miles. Bad news: Mateo goes back to Valencia for good in mid-December. Need to find another tandem partner.

54. Spoke with Mateo for 30 minutes about their families entirely in Spanish without checking her phone. «We talked for 30 minutes about our families, entirely in Spanish, and I only checked my phone once.»

## e132
Thomas corrige encore des copies. J'ai dessiné des roues et des vagues à côté de lui. Pistache s'est assise sur nos deux travaux. Chat très équitable.

55. Évalue l'équité de Chat. «Chat très équitable.»
56. Draws wheels and waves next to Thomas while he corrects copies. «J'ai dessiné des roues et des vagues à côté de lui.»

## e133
1:1 with Sophie at 11. I had prepared it like a client pitch: a one-page doc, my impact over the year (Boussole research, the onboarding test results, the critique sessions I started), and the request in one sentence at the top. I was so nervous I'd rewritten the sentence nine times.

I started by telling her about the Orsa offer. I hadn't planned to, but it felt dishonest not to. She went pale and said 'you're leaving?'. I said no, I'd already declined, and that I wanted to stay, but differently. Her shoulders dropped about ten centimetres.

Then I asked: 80%, four days a week, Fridays off, from January. Lower salary, of course, prorated. I explained it's not about working less hard but about having room to breathe, and that if the company can't give raises right now, it can give time, which costs it less.

She didn't answer straight away. She asked a few practical questions about the onboarding project, rituals on Fridays, whether I'd still run the design critique on Thursdays. Then she said she had to check with HR but that she would push for it.

She came back at 4pm. Approved. 80% from January 4th, Fridays off, salary prorated, and she wants me to keep leading the critique sessions. I said thank you about fifteen times.

And then, before I left, she told me something else: when she escalated my request, she also used the moment to fight for Noé, arguing that the design team couldn't lose its junior while a senior was going part-time. They found budget to extend his contract until June. She told him this afternoon. So Noé stays, at least until June. I almost cried in the corridor. That secret had been sitting on my chest since September.

57. Values having room to breathe by working part-time. «I explained it's not about working less hard but about having room to breathe»
58. Almost cried in the corridor because a secret about Noé had been on her chest since September. «I almost cried in the corridor. That secret had been sitting on my chest since September.»

## e143
I was wrong about Bastien. I said in September he was rigid and that I'd never enjoy working with him. Today we paired for three hours on the onboarding components and it was the best working session I've had all year. His 'rules' are actually there so people like me can move fast without breaking things, and he bends them when there's a good reason: he added my 6px radius to the library as a token, with my name in the description. He also defended my work in October when nobody else did. Lesson: rigid on the surface isn't the same as closed.

59. Realizes rigid colleagues can be valuable partners. «rigid on the surface isn't the same as closed.»

## e145
11 novembre, férié. Grasse mat jusqu'à 8h (!!). Thomas corrige ses copies, moi je finis le logo de Hugo. Pistache dort sur les copies, évidemment.

60. Se réveille très tôt le matin. «Grasse mat jusqu'à 8h (!!).»
