# runs/labels-dev2-per-trait.json against corrected truth (902 judged cases)

Judge on uncontested cases: agrees with both-yes 100/100, with both-no 98/100

| item | reader yes, plan no: judge yes (writer added) / no (reader wrong) | plan yes, reader no: judge yes (reader missed) / no (writer left out) |
|---|---|---|
| e_group | 1 / 8 | 3 / 0 |
| e_seek | 4 / 0 | 13 / 6 |
| e_avoid | 7 / 4 | 28 / 2 |
| e_quiet | 8 / 13 | 8 / 1 |
| a_help | 1 / 0 | 31 / 3 |
| a_yield | 0 / 4 | 9 / 1 |
| a_blunt | 1 / 1 | 22 / 4 |
| a_self | 1 / 6 | 29 / 7 |
| c_plan | 0 / 1 | 30 / 2 |
| c_done | 0 / 18 | 3 / 7 |
| c_delay | 0 / 2 | 18 / 1 |
| c_mess | 1 / 1 | 41 / 1 |
| s_calm | 1 / 1 | 15 / 0 |
| s_shrug | 0 / 1 | 26 / 1 |
| s_worry | 0 / 0 | 10 / 18 |
| s_upset | 4 / 11 | 10 / 0 |
| o_new | 0 / 2 | 23 / 13 |
| o_idea | 0 / 4 | 12 / 0 |
| o_routine | 0 / 2 | 19 / 1 |
| o_pass | 0 / 0 | 25 / 8 |

| item | pole | corrected truth | prec / recall / false yes | verdict |
|---|---|---|---|---|
| e_group | extra high | 45 | 0.84 / 0.91 / 0.018 | drop |
| e_seek | extra high | 44 | 1.00 / 0.70 / 0.000 | keep |
| e_avoid | extra low | 52 | 0.86 / 0.46 / 0.009 | keep |
| e_quiet | extra low | 84 | 0.85 / 0.90 / 0.033 | keep |
| a_help | agree high | 67 | 1.00 / 0.54 / 0.000 | keep |
| a_yield | agree high | 50 | 0.91 / 0.82 / 0.009 | keep |
| a_blunt | agree low | 41 | 0.95 / 0.46 / 0.002 | keep |
| a_self | agree low | 41 | 0.62 / 0.24 / 0.014 | drop |
| c_plan | consc high | 90 | 0.98 / 0.66 / 0.003 | keep |
| c_done | consc high | 57 | 0.74 / 0.95 / 0.045 | drop |
| c_delay | consc low | 43 | 0.93 / 0.58 / 0.005 | keep |
| c_mess | consc low | 61 | 0.95 / 0.33 / 0.002 | keep |
| s_calm | stabi high | 33 | 0.93 / 0.42 / 0.002 | keep |
| s_shrug | stabi high | 39 | 0.93 / 0.33 / 0.002 | keep |
| s_worry | stabi low | 21 | 0.92 / 0.52 / 0.002 | keep |
| s_upset | stabi low | 58 | 0.81 / 0.83 / 0.026 | drop |
| o_new | intel high | 75 | 0.96 / 0.69 / 0.005 | keep |
| o_idea | intel high | 29 | 0.81 / 0.59 / 0.009 | drop |
| o_routine | intel low | 24 | 0.71 / 0.21 / 0.004 | drop |
| o_pass | intel low | 25 | nan / 0.00 / 0.000 | drop |

| trait | high items kept | low items kept | drawn? |
|---|---|---|---|
| agreeableness | 2 | 1 | no |
| conscientiousness | 1 | 2 | no |
| extraversion | 1 | 2 | no |
| intellect | 1 | 0 | no |
| stability | 2 | 1 | no |
