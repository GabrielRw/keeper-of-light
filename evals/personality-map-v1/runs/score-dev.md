# runs/labels-dev.json: 195 entries, labeller qwen3.5-4b, items items-v1

Quotes found in their entry: 299/306 = 0.977 (pass >= 0.95)

| item | pole | truth | all prec / recall / false yes | gemma-4-e4b prec / recall / false yes | qwen3.5-4b prec / recall / false yes | verdict |
|---|---|---|---|---|---|---|
| e_group | extra high | 15 | 0.67 / 0.93 / 0.039 | 1.00 / 0.80 / 0.000 | 0.59 / 1.00 / 0.078 | drop |
| e_seek | extra high | 20 | 0.50 / 0.15 / 0.017 | 0.00 / 0.00 / 0.012 | 0.60 / 0.30 / 0.022 | drop |
| e_avoid | extra low | 19 | 0.88 / 0.37 / 0.006 | 0.83 / 0.45 / 0.012 | 1.00 / 0.25 / 0.000 | keep |
| e_quiet | extra low | 23 | 0.62 / 0.91 / 0.076 | 0.75 / 0.82 / 0.036 | 0.55 / 1.00 / 0.114 | drop |
| a_help | agree high | 15 | 0.50 / 0.40 / 0.033 | 1.00 / 0.50 / 0.000 | 0.33 / 0.33 / 0.066 | drop |
| a_yield | agree high | 9 | 1.00 / 0.67 / 0.000 | 1.00 / 0.62 / 0.000 | 1.00 / 1.00 / 0.000 | keep |
| a_blunt | agree low | 10 | 0.88 / 0.70 / 0.005 | 0.80 / 0.57 / 0.011 | 1.00 / 1.00 / 0.000 | keep |
| a_self | agree low | 9 | nan / 0.00 / 0.000 | nan / 0.00 / 0.000 | nan / 0.00 / 0.000 | drop |
| c_plan | consc high | 36 | 0.80 / 0.89 / 0.050 | 0.81 / 0.94 / 0.052 | 0.79 / 0.83 / 0.049 | drop |
| c_done | consc high | 12 | 0.27 / 1.00 / 0.175 | 0.29 / 1.00 / 0.110 | 0.27 / 1.00 / 0.239 | drop |
| c_delay | consc low | 11 | 1.00 / 0.45 / 0.000 | 1.00 / 0.38 / 0.000 | 1.00 / 0.67 / 0.000 | keep |
| c_mess | consc low | 16 | 1.00 / 0.25 / 0.000 | 1.00 / 0.33 / 0.000 | nan / 0.00 / 0.000 | keep |
| s_calm | stabi high | 9 | 0.27 / 0.67 / 0.086 | 0.50 / 0.50 / 0.022 | 0.22 / 0.80 / 0.147 | drop |
| s_shrug | stabi high | 10 | 1.00 / 0.40 / 0.000 | 1.00 / 0.17 / 0.000 | 1.00 / 0.75 / 0.000 | keep |
| s_worry | stabi low | 15 | 0.69 / 0.73 / 0.028 | 0.71 / 0.56 / 0.023 | 0.67 / 1.00 / 0.032 | drop |
| s_upset | stabi low | 28 | 0.65 / 0.61 / 0.054 | 0.73 / 0.69 / 0.051 | 0.55 / 0.50 / 0.057 | drop |
| o_new | intel high | 9 | 0.64 / 0.78 / 0.022 | 0.71 / 0.71 / 0.023 | 0.50 / 1.00 / 0.020 | drop |
| o_idea | intel high | 14 | 0.83 / 0.71 / 0.011 | 0.78 / 0.70 / 0.024 | 1.00 / 0.75 / 0.000 | drop |
| o_routine | intel low | 13 | 0.46 / 0.85 / 0.071 | 0.43 / 0.75 / 0.044 | 0.47 / 0.89 / 0.099 | drop |
| o_pass | intel low | 8 | 1.00 / 0.38 / 0.000 | 1.00 / 0.25 / 0.000 | 1.00 / 0.50 / 0.000 | keep |

| trait | high items kept | low items kept | drawn? |
|---|---|---|---|
| agreeableness | 1 | 1 | no |
| conscientiousness | 0 | 2 | no |
| extraversion | 0 | 1 | no |
| intellect | 0 | 1 | no |
| stability | 1 | 0 | no |
