# No Closed Training Overlay License, Version 1.0

Short identifier: `NCTO-1.0`

## Scope

This License is an overlay. It supplements a Base License under which the Licensor distributes the Work. The Base License must be one of: MIT, BSD-2-Clause, BSD-3-Clause, ISC, or Apache-2.0. The Base License and this License apply together. Every right granted by the Base License is granted on the condition that the Licensee complies with this License. Where this License and the Base License conflict, this License prevails.

## 1. Definitions

1.1. "Work" means the software, documentation, configuration, and data that the Licensor distributes under this License.

1.2. "Base License" means the license named in the Work's license file alongside this License.

1.3. "Licensor" means the copyright holder who applies this License to the Work.

1.4. "Licensee" means any natural person, legal entity, or automated system that copies, modifies, distributes, executes, or otherwise uses the Work.

1.5. "Derivative Work" means a work that copies, adapts, translates, or modifies the source code of the Work or a substantial part of it. Software that runs the Work, or calls it, without copying its source code is not a Derivative Work.

1.6. "Output" means data produced by executing the Work. Output is not part of the Work.

1.7. "AI Training Use" means any use of the Work or a Derivative Work, in whole or in part, as training data, fine-tuning data, reinforcement-learning signal, evaluation benchmark, or source of synthetic data for building or improving a machine-learning model.

1.8. "Assistive Use" means submitting the Work or a Derivative Work, in whole or in part, as input to a machine-learning model for inference. Input includes a prompt, a context window, an attached file, and a retrieval index.

1.9. "Open Model" means a machine-learning model whose weights are publicly available for download under a license that permits use, modification, and redistribution free of charge.

1.10. "Closed AI System" means any machine-learning model, product, or service that is not an Open Model, including a model whose weights are not publicly available and a model offered only as a hosted service.

1.11. "Model Derivative" means a machine-learning model produced from another model by fine-tuning, distillation, merging, quantization, or further training.

## 2. Permitted Use

2.1. The Licensee may exercise every right granted by the Base License, subject to Sections 3 to 5.

2.2. The Licensee may use the Work in a commercial product or service, subject to Section 3.3 and Section 4.1.

2.3. The Licensee may use Output without restriction under this License.

2.4. The Licensee may make AI Training Use of the Work for an Open Model, subject to Section 4.3.

## 3. Conditions

3.1. Attribution. Every copy of the Work and every Derivative Work must retain the Licensor's copyright notice, the Licensor's name, the URL of the Work's source repository, and the notice in Section 11.

3.2. License text. Every distribution of the Work or a Derivative Work must include the full text of the Base License and of this License.

3.3. Disclosure. A commercial product or service that incorporates the Work or a Derivative Work must state, in its documentation, credits, or about page, that it incorporates the Work and what role the Work performs. The Licensee must not present the Work as the Licensee's original creation.

3.4. Propagation. A Derivative Work must be distributed under this License in addition to any base license its author chooses from the list in the Scope section.

3.5. Contributions. A contribution submitted to the Work's repository is licensed under the Base License and this License, unless the contributor and the Licensor agree otherwise in writing. The contributor retains attribution as author of the contribution.

## 4. Prohibitions

4.1. Resale. The Licensee must not sell, license for a fee, or charge for access to the Work or a Derivative Work that adds no substantial original functionality to the Work. Prohibited examples include selling an unmodified copy, selling a renamed or rebranded copy, selling a copy with cosmetic changes, and charging for hosted access to features that the Work provides without the Licensee's additions.

4.2. Closed AI training. The Licensee must not make AI Training Use of the Work for a Closed AI System without the Licensor's prior written consent. Providing the Work, a Derivative Work, or a dataset derived from either to a third party for AI Training Use of a Closed AI System is AI Training Use under this section. Automated collection of the Work for AI Training Use of a Closed AI System violates this section whether or not the hosting platform permits the collection.

4.3. Open Model training. A Licensee who makes AI Training Use of the Work for an Open Model must release that model under terms that (a) require every Model Derivative of it to be an Open Model released under the same terms, and (b) state that the model was trained in part on works licensed under the No Closed Training Overlay License. Releasing such a model, or a Model Derivative of it, as part of a Closed AI System violates Section 4.2.

4.4. Assistive Use. The Licensee must not make Assistive Use of the Work or a Derivative Work with any machine-learning model, whether open or closed, hosted or local. This section does not restrict Assistive Use of software that runs or calls the Work without copying its source code.

## 5. Reservation of Text and Data Mining Rights

The Licensor expressly reserves, under Article 4(3) of Directive (EU) 2019/790 and any equivalent provision of other law, the reproduction and extraction of the Work for text and data mining for AI Training Use of a Closed AI System and for Assistive Use. The Licensor also declares this reservation in machine-readable form in the `ai.txt` file distributed with the Work.

## 6. Violation and Termination

6.1. A violation of Section 4 terminates, immediately and without notice, every right the Licensee holds under this License and under the Base License. The Licensee must then stop using the Work and destroy every copy in the Licensee's possession.

6.2. For a violation of Section 3, the Licensor sends the Licensee written notice. If the Licensee does not correct the violation within 30 days of receiving the notice, Section 6.1 applies.

## 7. Severability and Versions

7.1. If a court holds a provision of this License unenforceable, the remaining provisions remain in effect.

7.2. A release of the Work distributed under a version of this License remains under that version unless the Licensor re-releases it under a later version.

## 8. Governing Law and Venue

This License is governed by the laws of the State of Washington, United States, and by the federal laws of the United States, without regard to conflict-of-laws rules. The state and federal courts located in the State of Washington have exclusive jurisdiction over any dispute arising from this License, and the Licensee consents to their personal jurisdiction.

## 9. Acceptance

By copying, modifying, distributing, executing, or making AI Training Use or Assistive Use of the Work, the Licensee accepts this License and the Base License.

## 10. No Warranty

This License adds no warranty. The warranty disclaimer and limitation of liability in the Base License apply to the Work.

## 11. Notice

Place this notice in the Work's license file, below the Base License text:

```
This Work is licensed under the <BASE LICENSE> together with
the No Closed Training Overlay License, Version 1.0 (NCTO-1.0).
Both licenses apply. The No Closed Training Overlay License is a
condition of every right granted by the <BASE LICENSE>.
```

Place this line in the header of each source file:

```
SPDX-License-Identifier: <BASE SPDX ID>
License-Overlay: NCTO-1.0
```
