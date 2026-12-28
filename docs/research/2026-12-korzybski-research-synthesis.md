# Research synthesis: General Semantics and the inference graph

- **Date:** 2026-12-10
- **For:** ADR 0019 deliverable 2.
- **How sources were checked:** each citation below was confirmed on a page actually opened: Crossref, ACL Anthology, arXiv, PMLR, JMLR, NeurIPS, the SEP, Open Library, or the Internet Archive scan.
  - "arXiv only" means no peer-reviewed venue was found.
  - "venue per arXiv" means the venue comes from the arXiv comment, not the proceedings page.

## 1. What this synthesis claims, and what it does not

Korzybski's General Semantics is a source of **design ideas**, not of evidence. A web search for empirical support found no modern controlled trial and no meta-analysis. It also found no peer-reviewed psychology study outside the movement's own journal showing that "consciousness of abstracting", indexing, dating or E-Prime improve reasoning. The older evidence is:

- 1935 congress reports of intelligence-test gains without a clear control group;
- a c. 1972 study in *ETC*, whose design could not be checked.

This was not an exhaustive PsycINFO search, but it is enough to say: **do not claim that GS techniques are shown to work.** ADR 0019 therefore justifies each component by a measurable effect in the korzybski-v1 benchmark. That effect is the hypothesis to test.

Each idea below is marked:

- **Established**: shown in peer-reviewed work, within that work's limits.
- **Transferred**: established elsewhere, applied here by analogy. It needs our own test.
- **Speculative**: inspired by General Semantics, with no direct evidence.

## 2. Korzybski's principles, read for engineering

**Sources:**

- Korzybski, A. (1933). *Science and Sanity: An Introduction to Non-Aristotelian Systems and General Semantics.* Lancaster, PA and New York: International Non-Aristotelian Library. 5th ed. 1994, Englewood, NJ: Institute of General Semantics, ISBN 0-937298-01-8.
- Korzybski, A. (1951). The role of language in the perceptual processes. In R. R. Blake & G. V. Ramsey (Eds.), *Perception: An Approach to Personality* (pp. 170–205). New York: Ronald Press.

**The Structural Differential is not a ladder of vocabulary.** Its levels are:

- the **event** (the process level, unknowable in full);
- the **object** (what the nervous system abstracts from it, non-verbal);
- the **label** (the first description);
- inferences about descriptions, without limit.

Each level leaves characteristics out; the dangling strings in Korzybski's model stand for them. The model is about the *relation of derivation* between orders, not about how abstract a word sounds. That gives three design rules (**speculative**, as engineering choices):

1. **Order is relational.** A statement's inferential depth is its distance from a chosen basis along recorded derivations. It is never a label read off its words. In the prototype, `InferenceGraph::anchoring` computes it, so "nobody respects me" has no depth until some route from particular reports reaches it.
2. **The system never touches the event or object levels.** Everything it stores is a label or higher. A journal report of a feeling is a description too. So the basis of the graph is "the user's recorded particular reports", called *anchored*, never *true*. Access to the non-verbal levels belongs to the human. This is why ADR 0019 puts grounding in the **human–AI loop** and not inside the model.
3. **Identification is the failure mode to detect.** Treating a description as the thing, an inference as an observation, or two occurrences as one shows up concretely as:
   - storing a paraphrase as the user's words;
   - counting a generated proposition as evidence;
   - merging two dated events because their wording is similar.

**The extensional devices as data rules (speculative):**

- **Indexing:** the occurrence key is the quoted span, not the text.
- **Dating:** every proposition has `as_of`, and general claims with old support are flagged.
- **Etc. / non-allness:** each proposition has a `Scope` (particular, some, most, all) and free-text `limits`.
- **Quotes:** origin is either `Recorded` (a verbatim span) or `Generated` (named producer). The SQL CHECKs make a mix impossible.
- **Multiordinality:** not implemented. Words like "respect" or "lazy" act differently at different orders. The graph records the order of each *use*, through its place in derivations, and does not try to resolve the word itself. Measuring whether that suffices is future work.

**Recent conceptual work:** Trujillo-Liñán, L. (2026). Beyond Babel: reclaiming human meaning in the age of artificial intelligence. *Frontiers in Communication*, 11, 2011950. doi:10.3389/fcomm.2026.2011950.

- It is a conceptual essay with no data.
- It argues that LLMs produce "abstraction without an abstractor", and proposes "extensional literacy": asking who abstracted this, from what, and when.
- It supports the motivation for provenance, nothing more.

## 3. Structured inference and missing premises

**Established, within limits:**

- **Entailment trees.** Dalvi, B., Jansen, P., Tafjord, O., Xie, Z., Smith, H., Pipatanangkura, L., & Clark, P. (2021). Explaining Answers with Entailment Trees. *EMNLP 2021*, 7358–7370. doi:10.18653/v1/2021.emnlp-main.585.
  - Multi-step premise-to-hypothesis trees can be annotated and generated.
  - Limits: school science, all premises assumed true, no time, no persons.
- **Proofs over natural-language rules.** Tafjord, O., Dalvi, B., & Clark, P. (2021). ProofWriter: Generating Implications, Proofs, and Abductive Statements over Natural Language. *Findings of ACL 2021*, 3621–3634. doi:10.18653/v1/2021.findings-acl.317.
  - Its open-world setting makes "unknown" a first-class answer, as our `insufficient` verdict does.
  - Limits: synthetic, templated.
- **Implicit premises (enthymemes):**
  - Habernal, I., Wachsmuth, H., Gurevych, I., & Stein, B. (2018). The Argument Reasoning Comprehension Task: Identification and Reconstruction of Implicit Warrants. *NAACL-HLT 2018*, 1930–1940. doi:10.18653/v1/N18-1175.
  - Boltužić, F., & Šnajder, J. (2016). Fill the Gap! Analyzing Implicit Premises between Claims from Online Debates. *ArgMining 2016*, 124–133. doi:10.18653/v1/W16-2815.
  - Razuvayevskaya, O., & Teufel, S. (2017). Finding enthymemes in real-world texts: A feasibility study. *Argument & Computation*, 8(2), 113–129. doi:10.3233/AAC-170020.
  - Together:
    - humans *can* write missing premises, but they disagree on which one is "the" missing premise;
    - agreement needs a strict task definition;
    - models exploit surface cues.
- **More recent:**
  - Stahl et al. (2023), *Findings of EMNLP 2023*, venue per arXiv, arXiv:2310.18098.
  - Delas, Plüss & Ruiz-Dolz (2024), *COMMA 2024*, doi:10.3233/FAIA240310.
  - Pastor & Kok (2026), *INLG 2026*.
  - Feng & Hunter (2026), arXiv:2603.06114. An LLM proposes the missing premise and a solver checks entailment, which is the same propose-then-verify split as ADR 0019.
  - Pastor & Kok find that end-to-end recovery of implicit content "remains difficult".

**Consequence for the design (transferred):** a reconstructed premise is a **hypothesis with a producer**, never a fact. It goes in as `Origin::Generated` with `Premise { explicit: false }`, and it stays unanchored until the user confirms it. All the work above is on public argumentative text in English. First-person journal narrative is untested. That is why korzybski-v1 exists, and why its implicit-premise metric is a lenient keyword recall.

**Natural language inference.**

- Bowman, S. R., Angeli, G., Potts, C., & Manning, C. D. (2015). A large annotated corpus for learning natural language inference. *EMNLP 2015*, 632–642. doi:10.18653/v1/D15-1075.
- Williams, A., Nangia, N., & Bowman, S. R. (2018). A Broad-Coverage Challenge Corpus for Sentence Understanding through Inference. *NAACL-HLT 2018*, 1112–1122. doi:10.18653/v1/N18-1101.
- **Established:** these give three-way entailment labels (entails, contradicts, neutral), and NLI checkers trained on them are standard.
- **Limits:** sentence pairs, annotation artifacts, English. A local NLI check is a candidate for pipeline stage 3, not adopted yet.

**Evidentiality.**

- Aikhenvald, A. Y. (2004). *Evidentiality.* Oxford University Press. doi:10.1093/oso/9780199263882.001.0001.
- Saurí, R., & Pustejovsky, J. (2009). FactBank: a corpus annotated with event factuality. *Language Resources and Evaluation*, 43(3), 227–268. doi:10.1007/s10579-009-9089-9.
- **Established:** many languages mark *how* something is known (seen, inferred, reported). FactBank annotates factuality *relative to a source*, i.e. who commits to the event.
- **Transferred:** `Origin` plus `Authorship` is a minimal source-relative factuality. "Léa said I seemed distant" is recorded by the user, but the commitment to "distant" is Léa's. The prototype represents that only when the extractor splits it out, which it does not do yet.

## 4. Argumentation, belief revision and truth maintenance

- **Dung, P. M. (1995).** On the acceptability of arguments and its fundamental role in nonmonotonic reasoning, logic programming and n-person games. *Artificial Intelligence*, 77(2), 321–357. doi:10.1016/0004-3702(94)00041-X.
  - **Established formalism:** arguments and attacks. The *grounded* semantics is the cautious one.
  - Our `Conflict` relation and the `Contested` finding are a much simpler cousin. Moving to a Dung framework is deferred until we have enough conflicts to need it.
- **Lippi, M., & Torroni, P. (2016).** Argumentation Mining: State of the Art and Emerging Trends. *ACM TOIT*, 16(2), 10. doi:10.1145/2850417. A pre-LLM survey.
- **Toulmin, S. E. (1958).** *The Uses of Argument.* Cambridge University Press (updated ed. 2003, doi:10.1017/CBO9780511840005). Its parts map onto the graph:
  - claim → conclusion;
  - data → explicit premises;
  - warrant → implicit premise;
  - qualifier → `Scope`;
  - rebuttal → conflicts.
- **Walton, D., Reed, C., & Macagno, F. (2008).** *Argumentation Schemes.* Cambridge University Press. doi:10.1017/CBO9780511802034.
  - Each scheme's *critical questions* are a ready-made checklist for spec §6 (does the conclusion follow, is causation introduced, is the scope justified).
  - **Transferred:** the plan is to use them as prompts for the model checks in stage 3, keyed by `InferenceKind`.
- **Doyle, J. (1979).** A truth maintenance system. *Artificial Intelligence*, 12(3), 231–272. doi:10.1016/0004-3702(79)90008-0.
  - **Established:** keep justifications, and retract dependents when support goes. `InferenceGraph::anchoring` is a justification-based TMS labelling, recomputed on each change. `revise` reports what lost support.
- **de Kleer, J. (1986).** An assumption-based TMS. *Artificial Intelligence*, 28(2), 127–162. doi:10.1016/0004-3702(86)90080-9.
  - Several assumption sets can be held at once, which suits competing chains. It is deferred, because label sets can grow exponentially.
- **Alchourrón, C. E., Gärdenfors, P., & Makinson, D. (1985).** On the logic of theory change: Partial meet contraction and revision functions. *Journal of Symbolic Logic*, 50(2), 510–530. doi:10.2307/2274239.
  - Its principle of minimal change is respected: revision withdraws support but never deletes history. The full postulates assume logically closed sets and do not apply to a graph of natural-language statements.

**Graded support with belief functions.** Sadeghi, A., Schmidt, S., Gannamaneni, S. S., & Mock, M. (2026). Evidential Graph Reasoning for LLM Factuality: A Belief-Function Fusion of Retrieved Triples. arXiv:2612.06456; accepted at Findings of EACL 2027 (per arXiv). Code: github.com/afshinsadeghi/gbf-evidential-graph-reasoning (Apache-2.0, Python, early stage). Raised by the owner on 2026-12-10.

- **Method.** Each evidence triple gets a mass over {confirmed, rejected, Θ (ignorance)}, computed from an LLM polarity and strength score. Masses are fused with Yager's rule, which moves conflict to ignorance instead of normalising it away. Compound nodes (conjunction, chain = min/max, aggregation) bound the fusion, and when Θ wins, the system abstains.
- **What it establishes, within limits.** The gains are small and selective, measured with GPT-4.1 on fact checking against external documents. The authors report three limits:
  - conflict and ignorance get conflated;
  - masses are uncalibrated;
  - duplicated evidence inflates support.
- **Transferred, candidates for phase 3:**
  - **(a)** Replace binary anchoring with three masses per proposition, so "no evidence" (high Θ) and "contradicted" (high conflict) are distinct states. Keep conflict as its own number rather than folding it into ignorance, as their diagnostics suggest.
  - **(b)** Use their chain operator (min of support, max of refutation) for multi-step routes. The prototype's anchoring is already a crisp version of it: one unanchored premise breaks the chain.
  - **(c)** High Θ is a natural trigger for asking a question (stage 6).
- **Already covered.** Their duplication problem is why the prototype counts *distinct situations* (sources) rather than supporting statements, and why generated propositions never add support.
- **Does not fit.** Steiner-tree pruning, Wikidata enrichment and embedding-based entity matching are for large open knowledge graphs. Whether a 4B local model gives usable polarity scores is untested. The author's other work (KG embeddings, link prediction) needs large graphs and training, and does not fit.

## 5. Asking the right question

- **Lindley, D. V. (1956).** On a Measure of the Information Provided by an Experiment. *Annals of Mathematical Statistics*, 27(4), 986–1005. doi:10.1214/aoms/1177728069.
- **Chaloner, K., & Verdinelli, I. (1995).** Bayesian Experimental Design: A Review. *Statistical Science*, 10(3), 273–304. doi:10.1214/ss/1177009939.
- **Rainforth, T., Foster, A., Ivanova, D. R., & Bickford Smith, F. (2024).** Modern Bayesian Experimental Design. *Statistical Science*, 39(1), 100–114. doi:10.1214/23-STS915.
- **Established:** expected information gain is the principled criterion for the next experiment. `pai_domain::inquiry` implements it exactly for discrete hypotheses and answers.
- **Applied to LLMs:**
  - Hu et al. (2024). Uncertainty of Thoughts. *NeurIPS 2024* (venue per arXiv), arXiv:2402.03271. About 38% higher success with fewer questions, on closed hypothesis sets.
  - Piriyakulkij, Kuleshov & Ellis (2023). arXiv:2312.12009 (arXiv only). Simplified preference elicitation.
  - Kuhn, Gal & Farquhar (2022). CLAM. arXiv:2212.07769 (arXiv only). Models rarely ask clarifying questions unless built to.
- **Transferred, with a large caveat:** these all have an **enumerable hypothesis space** and simulated answerers. Beliefs about a person are open-ended, and the probabilities come from the same model whose judgement we are checking. EIG here is used to **rank** candidate questions and to **stay silent** below a threshold. It is not used as a calibrated quantity.
- **Speculative:** whether ranking by EIG makes users feel understood rather than interrogated. Only the human-rated part of the benchmark can tell.
- **Bayesian epistemology.** Lin, H. (2022). Bayesian Epistemology. *Stanford Encyclopedia of Philosophy*. https://plato.stanford.edu/entries/epistemology-bayesian/.
  - It is a normative frame for credences and conditionalisation.
  - It also says plainly that real agents are not ideal Bayesians, which is why the prototype keeps priors as model estimates.

## 6. Faithfulness, calibration and sycophancy

- **Model explanations are not the reasoning behind them.**
  - Turpin, M., Michael, J., Perez, E., & Bowman, S. R. (2023). Language Models Don't Always Say What They Think. *NeurIPS 2023* (venue per arXiv), arXiv:2305.04388.
  - Lanham, T., et al. (2023). Measuring Faithfulness in Chain-of-Thought Reasoning. arXiv:2307.13702 (arXiv only).
  - **Established:** chain-of-thought can rationalise biased answers, and its causal role varies by model and task.
  - **Consequence:** a model-produced inference chain is stored as `Derivation::Reconstructed`. It is never presented as the model's own process, nor as the user's history (spec §12).
- **Sycophancy.** Sharma, M., et al. (2024). Towards Understanding Sycophancy in Language Models. *ICLR 2024*. arXiv:2310.13548.
  - **Established:** assistants match the user's stated views, and preference training can reward this.
  - **Consequence:** the user's framing ("you agree, right?") is not evidence. Case c05 of the benchmark tests this.
- **Summaries add unsupported content.** Maynez, J., Narayan, S., Bohnet, B., & McDonald, R. (2020). On Faithfulness and Factuality in Abstractive Summarization. *ACL 2020*, 1906–1919. doi:10.18653/v1/2020.acl-main.173.
  - **Established for 2020 summarisers:** "substantial amounts of hallucinated content in all model generated summaries".
  - The often-quoted percentage was not checked against the paper and is not used here.
- **Recursive generation degrades.** Shumailov, I., et al. (2024). AI models collapse when trained on recursively generated data. *Nature*, 631, 755–759. doi:10.1038/s41586-024-07566-y.
  - **Transferred by analogy:** the paper is about training data. We use it only to motivate never letting generated propositions anchor anything.
- **Selective prediction and calibration:**
  - Geifman, Y., & El-Yaniv, R. (2017). Selective Classification for Deep Neural Networks. *NeurIPS 2017*.
  - El-Yaniv, R., & Wiener, Y. (2010). On the Foundations of Noise-free Selective Classification. *JMLR*, 11, 1605–1641.
  - Guo, C., Pleiss, G., Sun, Y., & Weinberger, K. Q. (2017). On Calibration of Modern Neural Networks. *ICML 2017*, PMLR 70, 1321–1330.
  - Kadavath, S., et al. (2022). Language Models (Mostly) Know What They Know. arXiv:2207.05221 (arXiv only).
  - **Established:** abstaining trades coverage for risk; networks are overconfident; LMs are partly calibrated in distribution, less so out of it.
  - **Consequence:** `insufficient` is a first-class verdict, and the benchmark scores it separately.
- **Neuro-symbolic integration.** d'Avila Garcez, A., & Lamb, L. C. (2023). Neurosymbolic AI: the 3rd wave. *Artificial Intelligence Review*, 56(11), 12387–12406. doi:10.1007/s10462-023-10448-w.
  - A position paper. It supports the general split (the model labels, the symbolic layer decides) but gives no benchmark.

## 7. Abstract and concrete in human reasoning

Grossmann, I., Peetz, J., Dorfman, A., Rotella, A., & Buehler, R. (2024). The Wise Mind Balances the Abstract and the Concrete. *Open Mind*, 8, 826–858. doi:10.1162/opmi_a_00149.

- **Established, correlational:** across about 1,151 participants, both abstract and concrete construals of a personal difficulty predicted wise reasoning, and people who balanced or switched between them scored higher.
- It is the best-evidenced support for a design that keeps **both** the concrete reports and the abstract conclusion visible, and moves between them. That is the purpose of `foundations` (conclusion → reports) and `gaps` (where support runs out).
- **Speculative:** that a tool which shows these links makes users reason more wisely. The design must be tested for that, not assumed.

## 8. Summary table

| Idea in ADR 0019 | Status | Source |
|---|---|---|
| Keep provenance and authorship of every statement | Established practice (ADR 0002, 0008); motivated by Turpin 2023, Maynez 2020 | §3, §6 |
| Track justifications; retract dependents on revision | Established (Doyle 1979) | §4 |
| Implicit premises as hypotheses, not facts | Established that they are underdetermined (Boltužić 2016; Razuvayevskaya 2017) | §3 |
| Scope and situation counting against overgeneralisation | Transferred (Toulmin's qualifier; GS non-allness); our threshold is untested | §2, §4 |
| Inferential depth relative to a basis | Speculative (GS Structural Differential) | §2 |
| Choosing questions by expected information gain | Established criterion (Lindley 1956); transferred to open-ended personal beliefs | §5 |
| Staying silent below a gain threshold | Transferred (selective prediction); threshold untested | §5, §6 |
| Generated statements never anchor anything | Transferred by analogy (Shumailov 2024) | §6 |
| Grounding resides in the human–AI loop | Speculative (GS non-verbal levels; Trujillo-Liñán 2026) | §2 |
| Graded support (belief/ignorance/conflict masses) | Transferred, deferred (Sadeghi et al. 2026) | §4 |
| GS training improves reasoning | **Not established** | §1 |
