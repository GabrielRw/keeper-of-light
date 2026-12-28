# runs/labels-dev2.json against corrected truth (902 judged cases)

Judge on uncontested cases: agrees with both-yes 100/100, with both-no 98/100

| item | reader yes, plan no: judge yes (writer added) / no (reader wrong) | plan yes, reader no: judge yes (reader missed) / no (writer left out) |
|---|---|---|
| e_group | 2 / 6 | 3 / 0 |
| e_seek | 4 / 0 | 15 / 6 |
| e_avoid | 2 / 6 | 34 / 2 |
| e_quiet | 6 / 11 | 20 / 1 |
| a_help | 1 / 1 | 41 / 3 |
| a_yield | 0 / 0 | 11 / 1 |
| a_blunt | 1 / 3 | 8 / 1 |
| a_self | 2 / 0 | 35 / 7 |
| c_plan | 1 / 4 | 20 / 1 |
| c_done | 0 / 20 | 5 / 3 |
| c_delay | 0 / 12 | 22 / 1 |
| c_mess | 0 / 2 | 44 / 1 |
| s_calm | 3 / 2 | 13 / 0 |
| s_shrug | 0 / 0 | 28 / 1 |
| s_worry | 0 / 0 | 8 / 19 |
| s_upset | 3 / 2 | 18 / 0 |
| o_new | 0 / 1 | 15 / 11 |
| o_idea | 0 / 6 | 11 / 0 |
| o_routine | 0 / 2 | 12 / 1 |
| o_pass | 0 / 0 | 24 / 7 |

| item | pole | corrected truth | prec / recall / false yes | verdict |
|---|---|---|---|---|
| e_group | extra high | 45 | 0.88 / 0.93 / 0.014 | keep |
| e_seek | extra high | 44 | 1.00 / 0.66 / 0.000 | keep |
| e_avoid | extra low | 52 | 0.68 / 0.25 / 0.014 | drop |
| e_quiet | extra low | 84 | 0.85 / 0.74 / 0.028 | drop |
| a_help | agree high | 67 | 0.96 / 0.39 / 0.002 | keep |
| a_yield | agree high | 50 | 1.00 / 0.78 / 0.000 | keep |
| a_blunt | agree low | 41 | 0.85 / 0.80 / 0.014 | drop |
| a_self | agree low | 41 | 1.00 / 0.12 / 0.000 | keep |
| c_plan | consc high | 90 | 0.93 / 0.78 / 0.013 | keep |
| c_done | consc high | 57 | 0.68 / 0.91 / 0.059 | drop |
| c_delay | consc low | 43 | 0.64 / 0.49 / 0.027 | drop |
| c_mess | consc low | 61 | 0.89 / 0.26 / 0.005 | keep |
| s_calm | stabi high | 33 | 0.90 / 0.55 / 0.004 | keep |
| s_shrug | stabi high | 39 | 1.00 / 0.28 / 0.000 | keep |
| s_worry | stabi low | 21 | 1.00 / 0.62 / 0.000 | keep |
| s_upset | stabi low | 58 | 0.95 / 0.67 / 0.005 | keep |
| o_new | intel high | 75 | 0.95 / 0.80 / 0.007 | keep |
| o_idea | intel high | 29 | 0.75 / 0.62 / 0.013 | drop |
| o_routine | intel low | 24 | 0.86 / 0.50 / 0.004 | keep |
| o_pass | intel low | 25 | 0.50 / 0.04 / 0.002 | drop |

| trait | high items kept | low items kept | drawn? |
|---|---|---|---|
| agreeableness | 2 | 1 | no |
| conscientiousness | 1 | 1 | no |
| extraversion | 2 | 0 | no |
| intellect | 1 | 1 | no |
| stability | 2 | 2 | yes |
