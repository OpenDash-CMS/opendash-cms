import { useState } from 'react';
import type { BuilderDocument } from '../builder/document.ts';
import type { TemplateEditIssue, TemplateEditPolicy } from '../api/studio.ts';
import { validateStudioTemplate } from './studioTemplatePolicy.ts';

export function useStudioTemplateStatus(identity: string, document: BuilderDocument, policy: TemplateEditPolicy | null) {
  const fingerprint = JSON.stringify([identity, document]);
  const localIssues = policy ? validateStudioTemplate(document, policy) : [];
  const [validation, setValidation] = useState<{ fingerprint: string; issues: TemplateEditIssue[]; candidateToken?: string } | null>(null);
  const current = validation?.fingerprint === fingerprint;
  const issues = localIssues.length > 0 ? localIssues : current ? validation.issues : [];
  return {
    fingerprint, issues, candidateToken: current ? validation.candidateToken : undefined, validated: Boolean(current && issues.length === 0 && validation.candidateToken),
    accept: (submitted: string, issues: TemplateEditIssue[], candidateToken?: string) => setValidation({ fingerprint: submitted, issues, candidateToken }),
  };
}
