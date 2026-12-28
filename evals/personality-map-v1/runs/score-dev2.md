# runs/labels-dev2.json: 483 entries, labeller qwen3.5-4b, items items-v2

Quotes found in their entry: 659/670 = 0.984 (pass >= 0.95)

| item | pole | truth | all prec / recall / false yes | gemma-4-e4b prec / recall / false yes | qwen3.5-4b prec / recall / false yes | verdict |
|---|---|---|---|---|---|---|
| e_group | extra high | 43 | 0.83 / 0.93 / 0.018 | 0.90 / 1.00 / 0.009 | 0.79 / 0.88 / 0.027 | drop |
| e_seek | extra high | 46 | 0.86 / 0.54 / 0.009 | 1.00 / 0.62 / 0.000 | 0.75 / 0.48 / 0.018 | keep |
| e_avoid | extra low | 47 | 0.58 / 0.23 / 0.018 | 0.67 / 0.25 / 0.009 | 0.54 / 0.23 / 0.027 | drop |
| e_quiet | extra low | 77 | 0.77 / 0.73 / 0.042 | 0.94 / 0.69 / 0.011 | 0.62 / 0.78 / 0.069 | drop |
| a_help | agree high | 69 | 0.93 / 0.36 / 0.005 | 0.80 / 0.25 / 0.010 | 1.00 / 0.46 / 0.000 | keep |
| a_yield | agree high | 51 | 1.00 / 0.76 / 0.000 | 1.00 / 0.81 / 0.000 | 1.00 / 0.68 / 0.000 | keep |
| a_blunt | agree low | 44 | 0.90 / 0.80 / 0.009 | 0.93 / 0.76 / 0.005 | 0.88 / 0.81 / 0.013 | keep |
| a_self | agree low | 45 | 0.60 / 0.07 / 0.005 | 1.00 / 0.05 / 0.000 | 0.50 / 0.08 / 0.009 | drop |
| c_plan | consc high | 91 | 0.93 / 0.77 / 0.013 | 1.00 / 0.83 / 0.000 | 0.88 / 0.71 / 0.025 | keep |
| c_done | consc high | 65 | 0.74 / 0.88 / 0.048 | 0.96 / 0.89 / 0.005 | 0.63 / 0.87 / 0.090 | drop |
| c_delay | consc low | 44 | 0.64 / 0.48 / 0.027 | 0.48 / 0.56 / 0.051 | 0.92 / 0.42 / 0.004 | drop |
| c_mess | consc low | 61 | 0.89 / 0.26 / 0.005 | 0.86 / 0.21 / 0.005 | 0.91 / 0.30 / 0.005 | keep |
| s_calm | stabi high | 28 | 0.75 / 0.54 / 0.011 | 0.80 / 0.57 / 0.004 | 0.73 / 0.52 / 0.017 | drop |
| s_shrug | stabi high | 40 | 1.00 / 0.28 / 0.000 | 1.00 / 0.19 / 0.000 | 1.00 / 0.33 / 0.000 | keep |
| s_worry | stabi low | 40 | 1.00 / 0.33 / 0.000 | 1.00 / 0.15 / 0.000 | 1.00 / 0.50 / 0.000 | keep |
| s_upset | stabi low | 54 | 0.88 / 0.67 / 0.012 | 0.94 / 0.59 / 0.005 | 0.83 / 0.74 / 0.018 | keep |
| o_new | intel high | 88 | 0.98 / 0.70 / 0.003 | 0.97 / 0.69 / 0.005 | 1.00 / 0.72 / 0.000 | keep |
| o_idea | intel high | 29 | 0.75 / 0.62 / 0.013 | 0.67 / 0.62 / 0.023 | 0.89 / 0.62 / 0.004 | drop |
| o_routine | intel low | 25 | 0.86 / 0.48 / 0.004 | 1.00 / 0.40 / 0.000 | 0.80 / 0.53 / 0.009 | keep |
| o_pass | intel low | 33 | 1.00 / 0.06 / 0.000 | 1.00 / 0.07 / 0.000 | 1.00 / 0.05 / 0.000 | keep |

| trait | high items kept | low items kept | drawn? |
|---|---|---|---|
| agreeableness | 2 | 1 | no |
| conscientiousness | 1 | 1 | no |
| extraversion | 1 | 0 | no |
| intellect | 1 | 2 | no |
| stability | 1 | 2 | no |
