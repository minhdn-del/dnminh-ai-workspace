import { useRef, type ReactNode } from 'react';
import { create } from 'zustand';
import { Button } from './Button';
import { Dialog } from './Dialog';

export interface Question {
  title: string;
  text?: ReactNode;
  /** The word on the button that goes ahead. */
  action: string;
  /** For what cannot be undone. */
  danger?: boolean;
}

interface Asked extends Question {
  answer: (yes: boolean) => void;
}

const useAsked = create<{ asked: Asked | null }>(() => ({ asked: null }));

/** Asks before something that is hard to take back. A second question answers the first one with no. */
export function confirmAction(question: Question): Promise<boolean> {
  return new Promise((resolve) => {
    useAsked.getState().asked?.answer(false);
    useAsked.setState({
      asked: {
        ...question,
        answer: (yes) => {
          useAsked.setState({ asked: null });
          resolve(yes);
        },
      },
    });
  });
}

/** Mount once per window. Questions come from `confirmAction`. */
export function Confirmer({ cancelLabel }: { cancelLabel: string }) {
  const { asked } = useAsked();
  // The words stay while the dialog leaves.
  const shown = useRef<Asked | null>(null);
  if (asked) shown.current = asked;
  const question = shown.current;
  if (!question) return null;
  return (
    <Dialog
      open={!!asked}
      role="alertdialog"
      title={question.title}
      description={question.text}
      onClose={() => asked?.answer(false)}
      footer={
        <>
          <Button variant="quiet" onClick={() => asked?.answer(false)}>{cancelLabel}</Button>
          <Button variant={question.danger ? 'danger' : 'primary'} onClick={() => asked?.answer(true)}>
            {question.action}
          </Button>
        </>
      }
    />
  );
}
