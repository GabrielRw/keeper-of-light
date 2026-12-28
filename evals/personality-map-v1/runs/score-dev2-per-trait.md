# runs/labels-dev2-per-trait.json: 483 entries, labeller qwen3.5-4b, items items-v2

Quotes found in their entry: 668/677 = 0.987 (pass >= 0.95)

| item | pole | truth | all prec / recall / false yes | gemma-4-e4b prec / recall / false yes | qwen3.5-4b prec / recall / false yes | verdict |
|---|---|---|---|---|---|---|
| e_group | extra high | 43 | 0.82 / 0.93 / 0.020 | 0.85 / 0.94 / 0.014 | 0.79 / 0.92 / 0.027 | drop |
| e_seek | extra high | 46 | 0.87 / 0.59 / 0.009 | 1.00 / 0.67 / 0.000 | 0.76 / 0.52 / 0.018 | keep |
| e_avoid | extra low | 47 | 0.61 / 0.36 / 0.025 | 0.70 / 0.44 / 0.014 | 0.56 / 0.32 / 0.037 | drop |
| e_quiet | extra low | 77 | 0.76 / 0.88 / 0.052 | 0.93 / 0.89 / 0.016 | 0.61 / 0.88 / 0.083 | drop |
| a_help | agree high | 69 | 0.97 / 0.51 / 0.002 | 0.94 / 0.47 / 0.005 | 1.00 / 0.54 / 0.000 | keep |
| a_yield | agree high | 51 | 0.91 / 0.80 / 0.009 | 0.91 / 0.91 / 0.015 | 0.92 / 0.63 / 0.004 | keep |
| a_blunt | agree low | 44 | 0.90 / 0.41 / 0.005 | 0.88 / 0.41 / 0.005 | 0.92 / 0.41 / 0.004 | keep |
| a_self | agree low | 45 | 0.56 / 0.20 / 0.016 | 0.43 / 0.15 / 0.019 | 0.67 / 0.24 / 0.013 | drop |
| c_plan | consc high | 91 | 0.98 / 0.65 / 0.003 | 1.00 / 0.76 / 0.000 | 0.96 / 0.55 / 0.005 | keep |
| c_done | consc high | 65 | 0.75 / 0.85 / 0.043 | 0.89 / 0.89 / 0.015 | 0.67 / 0.82 / 0.071 | drop |
| c_delay | consc low | 44 | 0.93 / 0.57 / 0.005 | 0.91 / 0.56 / 0.005 | 0.94 / 0.58 / 0.004 | keep |
| c_mess | consc low | 61 | 0.90 / 0.31 / 0.005 | 0.88 / 0.25 / 0.005 | 0.92 / 0.36 / 0.005 | keep |
| s_calm | stabi high | 28 | 0.87 / 0.46 / 0.004 | 0.75 / 0.43 / 0.004 | 0.91 / 0.48 / 0.004 | keep |
| s_shrug | stabi high | 40 | 0.93 / 0.33 / 0.002 | 0.67 / 0.12 / 0.005 | 1.00 / 0.46 / 0.000 | keep |
| s_worry | stabi low | 40 | 1.00 / 0.30 / 0.000 | 1.00 / 0.20 / 0.000 | 1.00 / 0.40 / 0.000 | keep |
| s_upset | stabi low | 54 | 0.75 / 0.81 / 0.035 | 0.81 / 0.81 / 0.024 | 0.69 / 0.81 / 0.045 | drop |
| o_new | intel high | 88 | 0.96 / 0.59 / 0.005 | 0.96 / 0.56 / 0.005 | 0.96 / 0.63 / 0.005 | keep |
| o_idea | intel high | 29 | 0.81 / 0.59 / 0.009 | 0.73 / 0.69 / 0.018 | 1.00 / 0.46 / 0.000 | drop |
| o_routine | intel low | 25 | 0.71 / 0.20 / 0.004 | 0.33 / 0.10 / 0.009 | 1.00 / 0.27 / 0.000 | drop |
| o_pass | intel low | 33 | nan / 0.00 / 0.000 | nan / 0.00 / 0.000 | nan / 0.00 / 0.000 | drop |

| trait | high items kept | low items kept | drawn? |
|---|---|---|---|
| agreeableness | 2 | 1 | no |
| conscientiousness | 1 | 2 | no |
| extraversion | 1 | 0 | no |
| intellect | 1 | 0 | no |
| stability | 2 | 1 | no |
